use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use crate::errors::VcsError;
use crate::models::{GlobalConfig, ReindexResponse, VersionMeta, WorkspaceIndex, WorkspaceOverview};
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

    /// 校验并更新全局配置（业务校验下沉 core）
    pub fn update_global_config(server_port: Option<u16>) -> Result<(), VcsError> {
        let mut cfg = Self::load_global_config()?;
        if let Some(port) = server_port {
            if port == 0 {
                return Err(VcsError::InvalidOperation(
                    "服务端口必须在 1..=65535 之间".to_string(),
                ));
            }
            cfg.server_port = port;
        }
        Self::save_global_config(&cfg)
    }

    /// 加载全局配置（失败时打印告警并回退默认值，供 main 与 gui 共享）
    pub fn load_global_config_or_default() -> GlobalConfig {
        match Self::load_global_config() {
            Ok(cfg) => cfg,
            Err(e) => {
                eprintln!("警告: 读取全局配置失败，回退默认配置: {}", e);
                GlobalConfig::default()
            }
        }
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

    /// DRY 单一入口：初始化工作区目录（创建 cqvcs.yaml 与默认 .vcsignore 模板）
    pub fn init_workspace_dir(
        index_manager: &IndexManager,
        path: &Path,
        name_opt: Option<&str>,
    ) -> Result<WorkspaceIndex, VcsError> {
        fs::create_dir_all(path)?;

        let ws_name = name_opt
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                path.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "CarrotQuant-Workspace".to_string())
            });

        let index = index_manager.init_index(path, &ws_name)?;

        let ignore_path = path.join(".vcsignore");
        if !ignore_path.exists() {
            fs::write(&ignore_path, file_ops::render_default_vcsignore())?;
        }

        Ok(index)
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
            match Self::init_workspace_dir(&self.index_manager, clean_path, None) {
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
        let _ = Self::add_recent_workspace(&path_str);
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
                let is_real_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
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

                    scanned_count += 1;
                    existing_physical_dirs.insert(dir_key);

                    let mtime = entry
                        .metadata()
                        .and_then(|m| m.modified())
                        .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                    dir_entries.push((dir_name, mtime));
                }
            }

            dir_entries.sort_by(|(name_a, time_a), (name_b, time_b)| {
                time_a.cmp(time_b).then_with(|| name_a.cmp(name_b))
            });

            let mut cursor_head = index
                .active_version
                .as_deref()
                .filter(|v| index.versions.contains_key(*v))
                .map(str::to_string);
            let mut newly_added_versions = Vec::new();

            for (dir_name, mtime) in dir_entries {
                let dir_key = file_ops::normalize_name_key(&dir_name);
                // 优先按 meta.name 匹配（Windows 下忽略大小写）；仅在 meta.name 为空时回退匹配逻辑 ID
                let matched_ver_id = index
                    .versions
                    .iter()
                    .find_map(|(id, meta)| {
                        if !meta.name.is_empty() && file_ops::normalize_name_key(&meta.name) == dir_key {
                            Some(id.clone())
                        } else {
                            None
                        }
                    })
                    .or_else(|| {
                        index.versions.iter().find_map(|(id, meta)| {
                            if meta.name.is_empty() && file_ops::normalize_name_key(id) == dir_key {
                                Some(id.clone())
                            } else {
                                None
                            }
                        })
                    });

                if let Some(vid) = matched_ver_id {
                    if let Some(meta) = index.versions.get_mut(&vid) {
                        if meta.name.is_empty() || meta.name != dir_name {
                            meta.name = dir_name.clone();
                            fixed_nodes += 1;
                        }
                    }
                    if cursor_head.is_none() {
                        cursor_head = Some(vid);
                    }
                } else {
                    // 校验新目录名合法性，避免纳入非法名称后导致回收站无法还原
                    if let Err(e) = file_ops::validate_version_name(&dir_name) {
                        tracing::warn!("reindex 跳过非法目录名 '{}': {}", dir_name, e);
                        continue;
                    }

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
                            name: dir_name.clone(),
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

            // 2. 清洗 cqvcs.yaml 中存在但物理文件夹已被删除的悬空节点（已纳管且读取属性失败的不误删）
            let mut broken_versions = Vec::new();
            for (ver_id, meta) in &index.versions {
                let physical_name = IndexManager::version_dir_name(ver_id, meta);
                let key = file_ops::normalize_name_key(physical_name);
                if !existing_physical_dirs.contains(&key) && !unreadable_existing_dirs.contains(&key)
                {
                    broken_versions.push(ver_id.clone());
                }
            }

            for dead_ver in &broken_versions {
                DagEngine::prune_version(&mut index, dead_ver);
                fixed_nodes += 1;
            }

            // 2.1 清洗悬空 tags / branches / active_version（指向不存在版本 ID 的残余引用）
            let tag_before = index.tags.len();
            index.tags.retain(|_, ver| index.versions.contains_key(ver.as_str()));
            fixed_nodes += tag_before.saturating_sub(index.tags.len());

            let branch_before = index.branches.len();
            index
                .branches
                .retain(|_, ver| ver.is_empty() || index.versions.contains_key(ver.as_str()));
            fixed_nodes += branch_before.saturating_sub(index.branches.len());

            if index
                .active_version
                .as_deref()
                .is_some_and(|v| !index.versions.contains_key(v))
            {
                index.active_version = None;
                fixed_nodes += 1;
            }

            // 3. 重新同步 next_version_id（仅对齐 max_id + 1）
            index.next_version_id = index_manager.compute_next_version_id(ws_path, &index);

            // 4. 指针与活跃版本推进
            if let Some(latest_added) = newly_added_versions.last() {
                index.active_version = Some(latest_added.clone());
                index
                    .branches
                    .insert(index.active_branch.clone(), latest_added.clone());
            } else if index.active_version.is_none() {
                if let Some(c) = cursor_head {
                    if index.versions.contains_key(&c) {
                        index.active_version = Some(c.clone());
                        index.branches.insert(index.active_branch.clone(), c);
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
