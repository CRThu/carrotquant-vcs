use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use crate::errors::VcsError;
use crate::models::{
    version_sort_key, GlobalConfig, MetricDisplayConfig, MetricFieldConfig, ReindexResponse,
    VersionMeta, WorkspaceIndex, WorkspaceOverview,
};
use super::dag_engine::DagEngine;
use super::file_ops;
use super::index_manager::{IndexManager, INDEX_FILENAME};

/// 多工作区与应用全局上下文管理器
pub struct WorkspaceManager {
    current_workspace: Arc<RwLock<Option<PathBuf>>>,
    pub index_manager: Arc<IndexManager>,
}

impl WorkspaceManager {
    pub fn new() -> Self {
        Self {
            current_workspace: Arc::new(RwLock::new(None)),
            index_manager: Arc::new(IndexManager::new()),
        }
    }

    /// 获取全局配置文件路径 (~/.carrotquant/vcs/config.yaml 或 CARROTQUANT_VCS_CONFIG_PATH 环境变量)
    pub fn get_global_config_path() -> PathBuf {
        if let Ok(custom) = std::env::var("CARROTQUANT_VCS_CONFIG_PATH") {
            if !custom.trim().is_empty() {
                return PathBuf::from(custom.trim());
            }
        }
        if let Some(home) = dirs::home_dir() {
            home.join(".carrotquant").join("vcs").join("config.yaml")
        } else {
            PathBuf::from(".carrotquant_config.yaml")
        }
    }

    /// 读取全局配置（YAML 损坏时显式报错，避免静默覆盖原文件）
    pub fn load_global_config() -> Result<GlobalConfig, VcsError> {
        let config_path = Self::get_global_config_path();
        if !config_path.is_file() {
            return Ok(GlobalConfig::default());
        }
        let content = fs::read_to_string(&config_path)?;
        let config: GlobalConfig = serde_yaml::from_str(&content).map_err(|e| {
            VcsError::YamlError(format!("解析全局配置文件 {:?} 失败: {}", config_path, e))
        })?;
        Ok(config)
    }

    /// 原子保存全局配置（复用 file_ops::write_file_atomic，失败清理临时文件）
    pub fn save_global_config(config: &GlobalConfig) -> Result<(), VcsError> {
        let config_path = Self::get_global_config_path();
        let parent = config_path
            .parent()
            .ok_or_else(|| VcsError::IoError("无法定位全局配置父目录".to_string()))?;
        fs::create_dir_all(parent)?;

        let yaml_str = serde_yaml::to_string(config)?;
        file_ops::write_file_atomic(&config_path, &yaml_str)
    }

    /// 记录最近打开的工作区
    pub fn add_recent_workspace(path_str: &str) -> Result<(), VcsError> {
        let mut config = Self::load_global_config()?;
        let normalized = file_ops::normalize_path_str(Path::new(path_str));
        config
            .recent_workspaces
            .retain(|p| file_ops::normalize_path_str(Path::new(p)) != normalized);
        config.recent_workspaces.insert(0, normalized);
        if config.recent_workspaces.len() > 10 {
            config.recent_workspaces.truncate(10);
        }
        Self::save_global_config(&config)?;
        Ok(())
    }

    /// 移除指定的最近工作区，或清空全部 / 清理无效物理路径
    pub fn remove_recent_workspace(
        path_opt: Option<&str>,
        clean_invalid: bool,
    ) -> Result<Vec<String>, VcsError> {
        let mut config = Self::load_global_config()?;
        if let Some(target) = path_opt {
            let normalized_target = file_ops::normalize_path_str(Path::new(target));
            config
                .recent_workspaces
                .retain(|p| file_ops::normalize_path_str(Path::new(p)) != normalized_target);
        } else if clean_invalid {
            config.recent_workspaces.retain(|p| {
                let path = PathBuf::from(p);
                path.is_dir() && path.join(INDEX_FILENAME).is_file()
            });
        } else {
            config.recent_workspaces.clear();
        }
        Self::save_global_config(&config)?;
        Ok(config.recent_workspaces)
    }

    /// 获取当前活动工作区根路径
    pub fn get_active_workspace_path(&self) -> Result<PathBuf, VcsError> {
        let guard = self
            .current_workspace
            .read()
            .unwrap_or_else(|p| p.into_inner());
        guard
            .clone()
            .ok_or_else(|| VcsError::WorkspaceNotFound("当前尚未打开任何工作区".to_string()))
    }

    /// DRY 单一入口：初始化工作区目录（创建 cqvcs.yaml 与默认 .vcsignore 模板；metric_source 为 None 时不启用指标读取）
    pub fn init_workspace_dir(
        index_manager: &IndexManager,
        path: &Path,
        name_opt: Option<&str>,
        metric_source: Option<&str>,
    ) -> Result<WorkspaceIndex, VcsError> {
        let initial_metric = match metric_source {
            Some(raw) => Some(MetricDisplayConfig {
                source_file: Self::normalize_metric_source(raw)?,
                fields: Vec::new(),
                match_key: None,
                profiles: None,
            }),
            None => None,
        };

        fs::create_dir_all(path)?;

        let ws_name = name_opt
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                path.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "CarrotQuant-Workspace".to_string())
            });

        let index = index_manager.init_index_with_metric(path, &ws_name, initial_metric)?;

        let ignore_path = path.join(".vcsignore");
        if !ignore_path.exists() {
            fs::write(&ignore_path, file_ops::render_default_vcsignore())?;
        }

        Ok(index)
    }

    /// 校验并规范化指标文件路径（非空、相对安全路径、统一正斜杠、禁止内部保留文件）
    pub fn normalize_metric_source(raw: &str) -> Result<String, VcsError> {
        let source = raw.trim();
        if source.is_empty() {
            return Err(VcsError::InvalidOperation(
                "指标文件路径 (source_file) 不能为空".to_string(),
            ));
        }
        let clean_source = file_ops::sanitize_relative_path(source)?;
        if file_ops::should_skip_internal(&clean_source, true) {
            return Err(VcsError::InvalidOperation(
                "指标文件路径 (source_file) 不能指向内部保留文件".to_string(),
            ));
        }
        Ok(file_ops::normalize_path_str(&clean_source))
    }

    /// 校验并规范化单个指标展示字段
    pub fn normalize_metric_field(field: MetricFieldConfig) -> Result<MetricFieldConfig, VcsError> {
        let key = field.key.trim().to_string();
        if key.is_empty() {
            return Err(VcsError::InvalidOperation(
                "指标字段 key 不能为空".to_string(),
            ));
        }
        let label = field.label.trim().to_string();
        if label.is_empty() {
            return Err(VcsError::InvalidOperation(
                "指标字段 label 不能为空".to_string(),
            ));
        }
        Ok(MetricFieldConfig { key, label })
    }

    /// 校验并规范化字段列表（禁止同列表内出现重复 key）
    fn normalize_metric_field_list(
        list: Vec<MetricFieldConfig>,
    ) -> Result<Vec<MetricFieldConfig>, VcsError> {
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::with_capacity(list.len());
        for raw in list {
            let field = Self::normalize_metric_field(raw)?;
            if !seen.insert(field.key.clone()) {
                return Err(VcsError::InvalidOperation(format!(
                    "指标字段 key '{}' 重复",
                    field.key
                )));
            }
            out.push(field);
        }
        Ok(out)
    }

    /// 校验并规范化完整 MetricDisplayConfig（CLI 与 REST 共享单一内核）
    pub fn normalize_metric_display(
        mut md: MetricDisplayConfig,
    ) -> Result<MetricDisplayConfig, VcsError> {
        md.source_file = Self::normalize_metric_source(&md.source_file)?;
        md.match_key = md
            .match_key
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty());
        md.fields = Self::normalize_metric_field_list(md.fields)?;
        md.profiles = match md.profiles {
            Some(profiles) => {
                let mut normalized = indexmap::IndexMap::new();
                let mut seen_profiles = std::collections::HashSet::new();
                for (profile_name, list) in profiles {
                    let trimmed_name = profile_name.trim().to_string();
                    if trimmed_name.is_empty() {
                        return Err(VcsError::InvalidOperation(
                            "指标分组名称 (profile) 不能为空".to_string(),
                        ));
                    }
                    if !seen_profiles.insert(trimmed_name.clone()) {
                        return Err(VcsError::InvalidOperation(format!(
                            "指标分组名称 (profile) '{}' 重复",
                            trimmed_name
                        )));
                    }
                    let norm_list = Self::normalize_metric_field_list(list)?;
                    if !norm_list.is_empty() {
                        normalized.insert(trimmed_name, norm_list);
                    }
                }
                if normalized.is_empty() {
                    None
                } else {
                    Some(normalized)
                }
            }
            None => None,
        };
        Ok(md)
    }

    /// 设置指标来源文件（已有 metric_display 时保留 fields / match_key / profiles）
    pub fn set_metric_source(
        index_manager: &IndexManager,
        ws_path: &Path,
        raw_source: &str,
    ) -> Result<MetricDisplayConfig, VcsError> {
        let source_file = Self::normalize_metric_source(raw_source)?;
        index_manager.mutate_index(ws_path, |index| {
            let cfg = index
                .metric_display
                .get_or_insert_with(|| MetricDisplayConfig {
                    source_file: source_file.clone(),
                    fields: Vec::new(),
                    match_key: None,
                    profiles: None,
                });
            cfg.source_file = source_file;
            Ok(cfg.clone())
        })
    }

    /// 清空整个 metric_display 配置回 None（停止读取指标文件）
    pub fn clear_metric_display(
        index_manager: &IndexManager,
        ws_path: &Path,
    ) -> Result<(), VcsError> {
        index_manager.mutate_index(ws_path, |index| {
            index.metric_display = None;
            Ok(())
        })
    }

    /// 设置分类匹配键路径 match_key（未配置 source_file 时显式报错，严禁隐式补默认值）
    pub fn set_metric_match(
        index_manager: &IndexManager,
        ws_path: &Path,
        raw_key: &str,
    ) -> Result<MetricDisplayConfig, VcsError> {
        let key = raw_key.trim();
        if key.is_empty() {
            return Err(VcsError::InvalidOperation(
                "match_key 不能为空（如需清空请使用 --clear）".to_string(),
            ));
        }
        index_manager.mutate_index(ws_path, |index| {
            let cfg = index.metric_display.as_mut().ok_or_else(|| {
                VcsError::InvalidOperation(
                    "尚未配置指标来源文件，请先执行 'cqvcs metric source <PATH>'".to_string(),
                )
            })?;
            cfg.match_key = Some(key.to_string());
            Ok(cfg.clone())
        })
    }

    /// 清空分类匹配键 match_key（未配置 metric_display 或本无 match_key 时不写盘）
    pub fn clear_metric_match(
        index_manager: &IndexManager,
        ws_path: &Path,
    ) -> Result<Option<MetricDisplayConfig>, VcsError> {
        let current = index_manager.read_index(ws_path)?;
        match current.metric_display.as_ref() {
            None => return Ok(None),
            Some(cfg) if cfg.match_key.is_none() => return Ok(Some(cfg.clone())),
            Some(_) => {}
        }
        index_manager.mutate_index(ws_path, |index| {
            if let Some(cfg) = index.metric_display.as_mut() {
                cfg.match_key = None;
            }
            Ok(index.metric_display.clone())
        })
    }

    /// 添加或按 key 覆盖更新指标展示字段（未传 profile 作用于默认 fields；未配置 source_file 时显式报错）
    pub fn upsert_metric_field(
        index_manager: &IndexManager,
        ws_path: &Path,
        key: &str,
        label: &str,
        profile: Option<&str>,
    ) -> Result<(bool, MetricFieldConfig), VcsError> {
        let field = Self::normalize_metric_field(MetricFieldConfig {
            key: key.to_string(),
            label: label.to_string(),
        })?;
        let profile_name = match profile {
            Some(p) => {
                let trimmed = p.trim();
                if trimmed.is_empty() {
                    return Err(VcsError::InvalidOperation(
                        "profile 名称不能为空".to_string(),
                    ));
                }
                Some(trimmed.to_string())
            }
            None => None,
        };

        index_manager.mutate_index(ws_path, |index| {
            let cfg = index.metric_display.as_mut().ok_or_else(|| {
                VcsError::InvalidOperation(
                    "尚未配置指标来源文件，请先执行 'cqvcs metric source <PATH>'".to_string(),
                )
            })?;

            let list = match profile_name {
                Some(p_name) => cfg
                    .profiles
                    .get_or_insert_with(indexmap::IndexMap::new)
                    .entry(p_name)
                    .or_default(),
                None => &mut cfg.fields,
            };

            if let Some(existing) = list.iter_mut().find(|item| item.key == field.key) {
                *existing = field.clone();
                Ok((true, field))
            } else {
                list.push(field.clone());
                Ok((false, field))
            }
        })
    }

    /// 删除指标展示字段（profile 删空时自动移除该组；目标不存在显式报错）
    pub fn remove_metric_field(
        index_manager: &IndexManager,
        ws_path: &Path,
        raw_key: &str,
        profile: Option<&str>,
    ) -> Result<(), VcsError> {
        let key = raw_key.trim();
        if key.is_empty() {
            return Err(VcsError::InvalidOperation(
                "指标字段 key 不能为空".to_string(),
            ));
        }
        let profile_name = match profile {
            Some(p) => {
                let trimmed = p.trim();
                if trimmed.is_empty() {
                    return Err(VcsError::InvalidOperation(
                        "profile 名称不能为空".to_string(),
                    ));
                }
                Some(trimmed.to_string())
            }
            None => None,
        };

        index_manager.mutate_index(ws_path, |index| {
            let cfg = index.metric_display.as_mut().ok_or_else(|| {
                VcsError::InvalidOperation(
                    "尚未配置指标来源文件，请先执行 'cqvcs metric source <PATH>'".to_string(),
                )
            })?;

            match profile_name {
                Some(p_name) => {
                    let profiles = cfg.profiles.as_mut().ok_or_else(|| {
                        VcsError::InvalidOperation(format!("不存在指标分组 '{}'", p_name))
                    })?;
                    let list = profiles.get_mut(&p_name).ok_or_else(|| {
                        VcsError::InvalidOperation(format!("不存在指标分组 '{}'", p_name))
                    })?;
                    let before = list.len();
                    list.retain(|item| item.key != key);
                    if list.len() == before {
                        return Err(VcsError::InvalidOperation(format!(
                            "分组 '{}' 中未找到指标字段 '{}'",
                            p_name, key
                        )));
                    }
                    if list.is_empty() {
                        profiles.shift_remove(&p_name);
                    }
                    if profiles.is_empty() {
                        cfg.profiles = None;
                    }
                }
                None => {
                    let before = cfg.fields.len();
                    cfg.fields.retain(|item| item.key != key);
                    if cfg.fields.len() == before {
                        return Err(VcsError::InvalidOperation(format!(
                            "默认展示字段中未找到 '{}'",
                            key
                        )));
                    }
                }
            }
            Ok(())
        })
    }

    /// 切换/打开指定物理工作区（拒绝空/相对路径；不存在 cqvcs.yaml 时幂等初始化）
    pub fn open_workspace(&self, path: &Path) -> Result<WorkspaceOverview, VcsError> {
        let raw_str = path.to_string_lossy();
        let trimmed = raw_str.trim();
        let clean_path = Path::new(trimmed);
        if trimmed.is_empty() || !clean_path.is_absolute() {
            return Err(VcsError::InvalidOperation(
                "工作区路径必须为非空绝对路径".to_string(),
            ));
        }

        fs::create_dir_all(clean_path)?;

        let index_file = clean_path.join(INDEX_FILENAME);
        if index_file.exists() && !index_file.is_file() {
            return Err(VcsError::InvalidOperation(format!(
                "工作区索引路径 {:?} 不是普通文件，无法打开",
                index_file
            )));
        }
        if !index_file.is_file() {
            match Self::init_workspace_dir(&self.index_manager, clean_path, None, None) {
                Ok(_) | Err(VcsError::AlreadyExists(_)) => {}
                Err(e) => return Err(e),
            }
        }

        let path_buf = clean_path.to_path_buf();
        let (index, dag) = self.index_manager.with_workspace_lock(&path_buf, || {
            let index = self.index_manager.read_index(&path_buf)?;
            let dag = DagEngine::build_dag_graph(&path_buf, &self.index_manager, &index)?;
            Ok((index, dag))
        })?;

        let path_str = file_ops::normalize_path_str(&path_buf);
        if let Err(e) = Self::add_recent_workspace(&path_str) {
            tracing::warn!("写入最近工作区列表失败 ({}): {}", path_str, e);
        }
        let recent_workspaces = match Self::load_global_config() {
            Ok(cfg) => cfg.recent_workspaces,
            Err(e) => {
                tracing::warn!("读取全局配置 recent_workspaces 失败，回退空列表: {}", e);
                Vec::new()
            }
        };

        *self
            .current_workspace
            .write()
            .unwrap_or_else(|p| p.into_inner()) = Some(path_buf);

        Ok(WorkspaceOverview {
            active: true,
            workspace_path: Some(path_str),
            workspace: Some(index),
            dag: Some(dag),
            recent_workspaces,
        })
    }

    /// 关闭当前工作区，重置为未激活状态并返回空态概览
    pub fn close_workspace(&self) -> Result<WorkspaceOverview, VcsError> {
        *self
            .current_workspace
            .write()
            .unwrap_or_else(|p| p.into_inner()) = None;
        self.get_overview()
    }

    /// 获取当前工作区概览
    pub fn get_overview(&self) -> Result<WorkspaceOverview, VcsError> {
        let recent_workspaces = match Self::load_global_config() {
            Ok(cfg) => cfg.recent_workspaces,
            Err(e) => {
                tracing::warn!("读取全局配置 recent_workspaces 失败，回退空列表: {}", e);
                Vec::new()
            }
        };
        let ws_path = {
            let guard = self
                .current_workspace
                .read()
                .unwrap_or_else(|p| p.into_inner());
            guard.clone()
        };

        let ws_path = match ws_path {
            Some(p) => p,
            None => {
                return Ok(WorkspaceOverview {
                    active: false,
                    workspace_path: None,
                    workspace: None,
                    dag: None,
                    recent_workspaces,
                });
            }
        };

        let (index, dag) = self.index_manager.with_workspace_lock(&ws_path, || {
            let index = self.index_manager.read_index(&ws_path)?;
            let dag = DagEngine::build_dag_graph(&ws_path, &self.index_manager, &index)?;
            Ok((index, dag))
        })?;

        Ok(WorkspaceOverview {
            active: true,
            workspace_path: Some(file_ops::normalize_path_str(&ws_path)),
            workspace: Some(index),
            dag: Some(dag),
            recent_workspaces,
        })
    }

    /// 静态单点权威自愈入口（避免 CLI 额外构造 WorkspaceManager 污染 recent_workspaces）
    pub fn reindex_dir(
        index_manager: &IndexManager,
        ws_path: &Path,
    ) -> Result<ReindexResponse, VcsError> {
        index_manager.with_workspace_lock(ws_path, || {
            let mut index = index_manager.read_index(ws_path)?;

            let mut scanned_count = 0;
            let mut fixed_nodes = 0;
            let mut existing_physical_dirs: HashSet<String> = HashSet::new();

            let ignore_matcher = file_ops::load_vcsignore(ws_path);

            // 预收集已纳管版本的物理目录名，防止已纳管（含已锁定）目录被写入 .vcsignore 后误删
            let tracked_names: HashSet<String> = index
                .versions
                .iter()
                .map(|(id, meta)| file_ops::normalize_name_key(IndexManager::version_dir_name(id, meta)))
                .collect();

            // 1. 遍历工作区根目录：严禁跟随 symlink/Junction；跳过隐藏目录；仅对未纳管目录跳过 .vcsignore 命中项
            let mut dir_entries: Vec<(String, std::time::SystemTime)> = Vec::new();
            let mut unreadable_existing_dirs = std::collections::HashSet::new();
            for entry in fs::read_dir(ws_path)? {
                let entry = entry?;
                let dir_name = entry.file_name().to_string_lossy().to_string();
                let dir_key = file_ops::normalize_name_key(&dir_name);
                let is_real_dir = match entry.file_type() {
                    Ok(t) => t.is_dir(),
                    Err(e) => {
                        if tracked_names.contains(&dir_key) {
                            tracing::warn!(
                                "reindex 无法读取已纳管目录 '{}' 文件类型，已跳过裁剪: {}",
                                dir_name,
                                e
                            );
                            unreadable_existing_dirs.insert(dir_key);
                        } else {
                            tracing::warn!(
                                "reindex 无法读取未纳管条目 '{}' 文件类型，已跳过: {}",
                                dir_name,
                                e
                            );
                        }
                        continue;
                    }
                };
                if !is_real_dir {
                    continue;
                }
                let is_link = match file_ops::is_symlink_or_reparse(&entry.path()) {
                    Ok(v) => v,
                    Err(e) => {
                        if tracked_names.contains(&dir_key) {
                            tracing::warn!(
                                "reindex 无法读取已纳管目录 '{}' 属性，已跳过裁剪: {}",
                                dir_name,
                                e
                            );
                            unreadable_existing_dirs.insert(dir_key);
                        } else {
                            tracing::warn!(
                                "reindex 无法读取未纳管目录 '{}' 属性，已跳过: {}",
                                dir_name,
                                e
                            );
                        }
                        continue;
                    }
                };
                if !is_link {
                    if dir_name.starts_with('.') {
                        continue;
                    }
                    let is_tracked = tracked_names.contains(&dir_key);
                    if !is_tracked
                        && file_ops::is_ignored(&ignore_matcher, Path::new(&dir_name), true)
                    {
                        continue;
                    }
                    // 跳过非法或保留名未纳管目录后再计数，确保 scanned_count 仅统计有效目录
                    if !is_tracked {
                        if let Err(e) = file_ops::validate_version_dir(&dir_name) {
                            tracing::warn!("reindex 跳过非法目录名 '{}': {}", dir_name, e);
                            continue;
                        }
                    }

                    scanned_count += 1;
                    existing_physical_dirs.insert(dir_key);

                    let mtime = match entry.metadata().and_then(|m| m.modified()) {
                        Ok(t) => t,
                        Err(e) => {
                            tracing::warn!(
                                "reindex 无法读取目录 '{}' 修改时间，回退 UNIX_EPOCH: {}",
                                dir_name,
                                e
                            );
                            std::time::SystemTime::UNIX_EPOCH
                        }
                    };
                    dir_entries.push((dir_name, mtime));
                }
            }

            dir_entries.sort_by(|(name_a, time_a), (name_b, time_b)| {
                time_a.cmp(time_b).then_with(|| name_a.cmp(name_b))
            });

            // 2. 先清洗物理缺失节点与悬空引用，确保 active_branch 合法后再纳入未登记目录
            let mut broken_versions = Vec::new();
            for (ver_id, meta) in &index.versions {
                let physical_name = IndexManager::version_dir_name(ver_id, meta);
                let key = file_ops::normalize_name_key(physical_name);
                if !existing_physical_dirs.contains(&key) && !unreadable_existing_dirs.contains(&key)
                {
                    broken_versions.push(ver_id.clone());
                }
            }

            // 按 version_sort_key 稳定排序后再裁剪，消除 HashMap 遍历顺序不确定性
            broken_versions.sort_by(|a, b| version_sort_key(a).cmp(&version_sort_key(b)));
            for dead_ver in &broken_versions {
                DagEngine::prune_version(&mut index, dead_ver);
                fixed_nodes += 1;
            }

            // 2.1 清洗悬空 tags / branches / active_version（指向不存在版本 ID 的残余引用）
            let tag_before = index.tags.len();
            index.tags.retain(|_, ver| index.versions.contains_key(ver.as_str()));
            fixed_nodes += tag_before.saturating_sub(index.tags.len());

            let branch_before = index.branches.len();
            index.branches.retain(|_, ver| {
                ver.as_deref()
                    .is_none_or(|id| index.versions.contains_key(id))
            });
            fixed_nodes += branch_before.saturating_sub(index.branches.len());

            if index
                .active_version
                .as_deref()
                .is_some_and(|v| !index.versions.contains_key(v))
            {
                index.active_version = None;
                fixed_nodes += 1;
            }

            // 全部分支悬空被清空时恢复 main -> None，避免写出悬空 active_branch 或悬空 meta.branch
            if index.branches.is_empty() {
                index.branches.insert("main".to_string(), None);
                index.active_branch = "main".to_string();
                fixed_nodes += 1;
            } else if !index.branches.contains_key(&index.active_branch) {
                let aligned = index
                    .active_version
                    .as_deref()
                    .and_then(|v| index.versions.get(v))
                    .map(|m| m.branch.clone())
                    .filter(|b| index.branches.contains_key(b))
                    .or_else(|| index.branches.keys().next().cloned());
                if let Some(target_branch) = aligned {
                    index.active_branch = target_branch;
                    fixed_nodes += 1;
                }
            }

            // 优先以当前活跃分支头初始化 cursor_head，防止从更旧目录/非活跃分支分叉或回拨分支头
            let branch_head = index
                .branches
                .get(&index.active_branch)
                .and_then(|v| v.as_deref())
                .filter(|v| index.versions.contains_key(*v))
                .map(str::to_string);
            let mut cursor_head = branch_head.clone().or_else(|| {
                index
                    .active_version
                    .as_deref()
                    .filter(|v| {
                        index
                            .versions
                            .get(*v)
                            .is_some_and(|m| m.branch == index.active_branch)
                    })
                    .map(str::to_string)
            });
            let mut newly_added_versions = Vec::new();

            for (dir_name, mtime) in dir_entries {
                let dir_key = file_ops::normalize_name_key(&dir_name);
                // 优先按 meta.dir 匹配（Windows 下忽略大小写）；仅在 meta.dir 为空时回退匹配逻辑 ID
                let matched_ver_id = index
                    .versions
                    .iter()
                    .find_map(|(id, meta)| {
                        if !meta.dir.is_empty() && file_ops::normalize_name_key(&meta.dir) == dir_key {
                            Some(id.clone())
                        } else {
                            None
                        }
                    })
                    .or_else(|| {
                        index.versions.iter().find_map(|(id, meta)| {
                            if meta.dir.is_empty() && file_ops::normalize_name_key(id) == dir_key {
                                Some(id.clone())
                            } else {
                                None
                            }
                        })
                    });

                if let Some(vid) = matched_ver_id {
                    let mut same_branch = false;
                    if let Some(meta) = index.versions.get_mut(&vid) {
                        if meta.dir.is_empty() || meta.dir != dir_name {
                            meta.dir = dir_name.clone();
                            fixed_nodes += 1;
                        }
                        same_branch = meta.branch == index.active_branch;
                    }
                    // 仅在活跃分支无既有头指针时才用同分支目录初始化，避免回拨 branches[active_branch]
                    if cursor_head.is_none() && branch_head.is_none() && same_branch {
                        cursor_head = Some(vid);
                    }
                } else {
                    let next_id = index_manager.allocate_next_version_id(ws_path, &mut index);
                    let new_ver_id = format!("v{}", next_id);

                    let created_at_str = chrono::DateTime::<chrono::Local>::from(mtime)
                        .format("%Y-%m-%d %H:%M:%S")
                        .to_string();

                    let parents = match &cursor_head {
                        Some(p) => vec![p.clone()],
                        None => Vec::new(),
                    };

                    index.versions.insert(
                        new_ver_id.clone(),
                        VersionMeta {
                            dir: dir_name.clone(),
                            parents,
                            branch: index.active_branch.clone(),
                            title: dir_name.clone(),
                            created_at: created_at_str,
                            summary: "物理扫描自动纳入".to_string(),
                        },
                    );

                    cursor_head = Some(new_ver_id.clone());
                    newly_added_versions.push(new_ver_id);
                    fixed_nodes += 1;
                }
            }

            // 3. 重新同步 next_version_id（仅对齐 max_id + 1）
            index.next_version_id = index_manager.compute_next_version_id(ws_path, &index);

            // 4. 指针与活跃版本推进（严禁覆盖既有非空分支头为更旧目录）
            if let Some(latest_added) = newly_added_versions.last() {
                index.active_version = Some(latest_added.clone());
                index
                    .branches
                    .insert(index.active_branch.clone(), Some(latest_added.clone()));
            } else if index.active_version.is_none() {
                if let Some(head) = branch_head {
                    index.active_version = Some(head);
                } else if let Some(c) = cursor_head {
                    let is_same_branch = index
                        .versions
                        .get(&c)
                        .is_some_and(|m| m.branch == index.active_branch);
                    if is_same_branch {
                        index.active_version = Some(c.clone());
                        index
                            .branches
                            .insert(index.active_branch.clone(), Some(c));
                    }
                }
            }

            index_manager.write_index_atomic(ws_path, &index)?;

            Ok(ReindexResponse {
                scanned_count,
                fixed_nodes,
                cleaned_broken_references: broken_versions,
            })
        })
    }

    /// 物理目录遍历扫描自愈 (Re-Index & Self-Healing)
    pub fn reindex(&self) -> Result<ReindexResponse, VcsError> {
        let ws_path = self.get_active_workspace_path()?;
        Self::reindex_dir(&self.index_manager, &ws_path)
    }
}
