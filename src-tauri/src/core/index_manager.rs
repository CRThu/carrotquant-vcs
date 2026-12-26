use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::core::file_ops;
use crate::errors::VcsError;
use crate::models::{
    extract_version_number, MetricDisplayConfig, VersionDetail, VersionMeta, WorkspaceIndex,
};
use super::lock_manager;

/// 工作区根目录索引文件名（单一事实来源）
pub const INDEX_FILENAME: &str = "cqvcs.yaml";
/// 工作区跨进程事务锁文件名
pub const INDEX_LOCK_FILENAME: &str = ".cqvcs.lock";

/// 全局索引管理器（进程内 Mutex + OS 跨进程文件锁双层保护）
pub struct IndexManager {
    write_lock: Mutex<()>,
}

impl IndexManager {
    pub fn new() -> Self {
        Self {
            write_lock: Mutex::new(()),
        }
    }

    /// 在工作区级排他锁内执行事务（跨进程 File::lock + 进程内 Mutex）
    /// 锁由 OS 内核持有，进程崩溃会自动释放，无死锁文件风险。
    pub fn with_workspace_lock<T, F>(&self, workspace_root: &Path, f: F) -> Result<T, VcsError>
    where
        F: FnOnce() -> Result<T, VcsError>,
    {
        let _proc_guard = self
            .write_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let lock_path = workspace_root.join(INDEX_LOCK_FILENAME);
        let lock_file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)
            .map_err(|e| VcsError::IoError(format!("打开工作区事务锁失败: {}", e)))?;

        lock_file
            .lock()
            .map_err(|e| VcsError::IoError(format!("获取工作区跨进程锁失败: {}", e)))?;

        let result = f();

        // 显式释放后 Drop 兜底
        let _ = lock_file.unlock();
        result
    }

    /// 读取 workspace 根目录下的 cqvcs.yaml
    pub fn read_index(&self, workspace_root: &Path) -> Result<WorkspaceIndex, VcsError> {
        let index_path = workspace_root.join(INDEX_FILENAME);
        if !index_path.is_file() {
            return Err(VcsError::WorkspaceNotFound(format!(
                "未在 {:?} 找到 {} 文件",
                workspace_root, INDEX_FILENAME
            )));
        }

        let content = fs::read_to_string(&index_path)?;
        let index: WorkspaceIndex = serde_yaml::from_str(&content).map_err(|e| {
            VcsError::YamlError(format!("解析 {} 失败 (请检查 YAML 语法): {}", INDEX_FILENAME, e))
        })?;

        Ok(index)
    }

    /// 原子写入 cqvcs.yaml（调用方须已持有 with_workspace_lock）
    pub(crate) fn write_index_atomic(
        &self,
        workspace_root: &Path,
        index: &WorkspaceIndex,
    ) -> Result<(), VcsError> {
        let index_path = workspace_root.join(INDEX_FILENAME);
        let yaml_str = serde_yaml::to_string(index)
            .map_err(|e| VcsError::YamlError(format!("序列化 {} 失败: {}", INDEX_FILENAME, e)))?;
        file_ops::write_file_atomic(&index_path, &yaml_str)
    }

    /// 原子写入 cqvcs.yaml（自动获取进程内与跨进程锁）
    pub fn write_index(
        &self,
        workspace_root: &Path,
        index: &WorkspaceIndex,
    ) -> Result<(), VcsError> {
        self.with_workspace_lock(workspace_root, || {
            self.write_index_atomic(workspace_root, index)
        })
    }

    /// 在工作区排他锁内执行纯索引读写事务（加锁 -> 读取 -> 闭包修改 -> 原子落盘）
    pub fn mutate_index<T, F>(&self, workspace_root: &Path, f: F) -> Result<T, VcsError>
    where
        F: FnOnce(&mut WorkspaceIndex) -> Result<T, VcsError>,
    {
        self.with_workspace_lock(workspace_root, || {
            let mut index = self.read_index(workspace_root)?;
            let out = f(&mut index)?;
            self.write_index_atomic(workspace_root, &index)?;
            Ok(out)
        })
    }

    /// 初始化一个全新的 cqvcs.yaml（锁内判重，严禁覆写既有索引；默认 metric_display 为 None）
    pub fn init_index(
        &self,
        workspace_root: &Path,
        name: &str,
    ) -> Result<WorkspaceIndex, VcsError> {
        self.init_index_with_metric(workspace_root, name, None)
    }

    /// 锁内原子初始化 cqvcs.yaml（可显式传入初始 metric_display）
    pub(crate) fn init_index_with_metric(
        &self,
        workspace_root: &Path,
        name: &str,
        metric_display: Option<MetricDisplayConfig>,
    ) -> Result<WorkspaceIndex, VcsError> {
        self.with_workspace_lock(workspace_root, || {
            let index_path = workspace_root.join(INDEX_FILENAME);
            if index_path.exists() {
                return Err(VcsError::AlreadyExists(format!(
                    "工作区索引 {:?} 已存在，拒绝覆盖初始化",
                    index_path
                )));
            }

            let mut branches = indexmap::IndexMap::new();
            branches.insert("main".to_string(), None);

            let index = WorkspaceIndex {
                name: name.to_string(),
                active_version: None,
                active_branch: "main".to_string(),
                next_version_id: 1,
                metric_display,
                branches,
                tags: indexmap::IndexMap::new(),
                versions: HashMap::new(),
            };
            self.write_index_atomic(workspace_root, &index)?;
            Ok(index)
        })
    }

    /// 单点权威引用解析：依次支持 HEAD、逻辑 ID (v{N})、唯一物理目录名、tag、非空 branch
    pub fn resolve_ref(index: &WorkspaceIndex, input: &str) -> Result<String, VcsError> {
        Self::resolve_ref_inner(index, input, true)
    }

    /// 非分支引用解析：仅支持 HEAD、逻辑 ID (v{N})、唯一物理目录名与 tag（供 switch 无 -b 消除分支/标签同名冲突）
    pub fn resolve_non_branch_ref(index: &WorkspaceIndex, input: &str) -> Result<String, VcsError> {
        Self::resolve_ref_inner(index, input, false)
    }

    fn resolve_ref_inner(
        index: &WorkspaceIndex,
        input: &str,
        allow_branch: bool,
    ) -> Result<String, VcsError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(VcsError::InvalidOperation("版本引用不能为空".to_string()));
        }

        // 1. HEAD 指向当前活跃版本
        if trimmed == "HEAD" {
            return index.active_version.clone().ok_or_else(|| {
                VcsError::InvalidOperation("当前工作区尚未激活任何版本 (HEAD 为空)".to_string())
            });
        }

        // 2. 精确匹配逻辑版本 ID
        if index.versions.contains_key(trimmed) {
            return Ok(trimmed.to_string());
        }

        // 3. 匹配物理目录名（Windows 下忽略 ASCII 大小写，与 reindex/doctor 保持一致；重名显式报错）
        let trimmed_key = file_ops::normalize_name_key(trimmed);
        let matched_by_name: Vec<&String> = index
            .versions
            .iter()
            .filter(|(_, meta)| file_ops::normalize_name_key(&meta.dir) == trimmed_key)
            .map(|(vid, _)| vid)
            .collect();
        if matched_by_name.len() == 1 {
            return Ok(matched_by_name[0].clone());
        }
        if matched_by_name.len() > 1 {
            return Err(VcsError::InvalidOperation(format!(
                "物理目录名 '{}' 存在歧义，匹配到多个逻辑版本: {:?}；请改用逻辑 ID",
                trimmed, matched_by_name
            )));
        }

        // 4. 匹配业务标签
        if let Some(target_ver) = index.tags.get(trimmed) {
            if index.versions.contains_key(target_ver) {
                return Ok(target_ver.clone());
            }
            return Err(VcsError::VersionNotFound(format!(
                "标签 '{}' 指向的版本 '{}' 不存在",
                trimmed, target_ver
            )));
        }

        // 5. 匹配分支指针（仅 allow_branch 时启用；空指针分支显式报错）
        if allow_branch {
            if let Some(branch_ver) = index.branches.get(trimmed) {
                let Some(ver_id) = branch_ver.as_deref() else {
                    return Err(VcsError::InvalidOperation(format!(
                        "分支 '{}' 尚未包含任何版本",
                        trimmed
                    )));
                };
                if index.versions.contains_key(ver_id) {
                    return Ok(ver_id.to_string());
                }
                return Err(VcsError::VersionNotFound(format!(
                    "分支 '{}' 指向的版本 '{}' 不存在",
                    trimmed, ver_id
                )));
            }
            return Err(VcsError::VersionNotFound(format!(
                "未找到版本、目录名、标签或分支: '{}'",
                trimmed
            )));
        }

        Err(VcsError::VersionNotFound(format!(
            "未找到版本、目录名或标签: '{}'（如需切换分支请使用 'cqvcs switch -b {}'）",
            trimmed, trimmed
        )))
    }

    /// 单点权威解析版本物理目录名
    pub fn version_dir_name<'a>(version_id: &'a str, meta: &'a VersionMeta) -> &'a str {
        if meta.dir.is_empty() {
            version_id
        } else {
            &meta.dir
        }
    }

    /// 单点权威切换活跃版本（禁止将 active_branch 设为已删除的孤儿分支）
    pub fn set_active_version_in_index(
        index: &mut WorkspaceIndex,
        version_id: &str,
    ) -> Result<String, VcsError> {
        let branch = index
            .versions
            .get(version_id)
            .ok_or_else(|| VcsError::VersionNotFound(version_id.to_string()))?
            .branch
            .clone();

        index.active_version = Some(version_id.to_string());
        if index.branches.contains_key(&branch) {
            index.active_branch = branch;
        } else if !index.branches.contains_key(&index.active_branch) {
            if let Some((first_branch, _)) = index.branches.first() {
                index.active_branch = first_branch.clone();
            }
        }
        Ok(index.active_branch.clone())
    }

    /// 校验逻辑版本目录名在索引内唯一（Windows 下忽略 ASCII 大小写），防止磁盘目录缺失时产生重名脏索引
    pub fn ensure_version_name_unique(
        index: &WorkspaceIndex,
        name: &str,
        exclude_id: Option<&str>,
    ) -> Result<(), VcsError> {
        let key = file_ops::normalize_name_key(name);
        if key.is_empty() {
            return Ok(());
        }
        if let Some((conflict_id, _)) = index.versions.iter().find(|(vid, meta)| {
            exclude_id != Some(vid.as_str())
                && file_ops::normalize_name_key(Self::version_dir_name(vid, meta)) == key
        }) {
            return Err(VcsError::VersionAlreadyExists(format!(
                "索引中已存在同名版本 '{}' ({})",
                name, conflict_id
            )));
        }
        Ok(())
    }

    /// 单点权威解析版本引用并返回 (逻辑 ID, 校验后的物理目录路径)
    pub fn resolve_version_entry(
        workspace_root: &Path,
        index: &WorkspaceIndex,
        ref_str: &str,
    ) -> Result<(String, PathBuf), VcsError> {
        let ver_id = Self::resolve_ref(index, ref_str)?;
        let meta = index
            .versions
            .get(&ver_id)
            .ok_or_else(|| VcsError::VersionNotFound(ver_id.clone()))?;
        let dir = Self::resolve_version_dir(workspace_root, &ver_id, meta)?;
        Ok((ver_id, dir))
    }

    /// 单点权威解析版本物理路径（含路径穿越与越界校验）
    pub fn resolve_version_dir(
        workspace_root: &Path,
        version_id: &str,
        meta: &VersionMeta,
    ) -> Result<PathBuf, VcsError> {
        let dir_name = Self::version_dir_name(version_id, meta);
        file_ops::resolve_safe_child(workspace_root, dir_name)
    }

    /// 提取指定版本的完整详情（包括软锁状态、活跃状态、标签与解析后的指标）
    pub fn get_version_detail(
        &self,
        workspace_root: &Path,
        index: &WorkspaceIndex,
        version_id: &str,
    ) -> Result<VersionDetail, VcsError> {
        let meta = index
            .versions
            .get(version_id)
            .ok_or_else(|| VcsError::VersionNotFound(version_id.to_string()))?;

        let strategy_dir = Self::resolve_version_dir(workspace_root, version_id, meta)?;
        let is_locked = lock_manager::is_locked(&strategy_dir);
        let is_active = index.active_version.as_deref() == Some(version_id);

        // 收集该版本的标签
        let mut tags = Vec::new();
        for (tag_name, target_ver) in &index.tags {
            if target_ver == version_id {
                tags.push(tag_name.clone());
            }
        }

        // 仅在显式配置 metric_display 时读取指标产物（零隐式默认回退；单版本异常仅告警不拖垮整库查询）
        let mut metrics = None;
        if let Some(metric_cfg) = index.metric_display.as_ref() {
            let metric_source = metric_cfg.source_file.trim();
            if metric_source.is_empty() {
                tracing::warn!("版本 {} 跳过空的 metric_display.source_file", version_id);
            } else {
                match file_ops::resolve_readable_file(&strategy_dir, metric_source, true) {
                    Ok((_, metric_path)) if metric_path.is_file() => {
                        let too_large = fs::metadata(&metric_path)
                            .map(|m| m.len() > file_ops::MAX_TEXT_FILE_SIZE)
                            .unwrap_or(false);
                        if too_large {
                            tracing::warn!(
                                "版本 {} 的指标文件 {:?} 超过 {} 字节上限，已跳过",
                                version_id,
                                metric_path,
                                file_ops::MAX_TEXT_FILE_SIZE
                            );
                        } else {
                            match fs::read_to_string(&metric_path) {
                                Ok(content) => {
                                    // YAML 1.2 超集兼容 JSON，统一走 serde_yaml 解析
                                    match serde_yaml::from_str::<serde_json::Value>(&content) {
                                        Ok(val) => metrics = Some(val),
                                        Err(_) => tracing::warn!("指标文件解析失败: {:?}", metric_path),
                                    }
                                }
                                Err(e) => {
                                    tracing::warn!("读取指标文件失败 {:?}: {}", metric_path, e);
                                }
                            }
                        }
                    }
                    Ok(_) => {}
                    Err(e) => {
                        tracing::warn!(
                            "版本 {} 的指标路径 {:?} 非法或越界，已跳过: {}",
                            version_id,
                            metric_source,
                            e
                        );
                    }
                }
            }
        }

        Ok(VersionDetail {
            id: version_id.to_string(),
            meta: meta.clone(),
            is_locked,
            is_active,
            tags,
            metrics,
        })
    }

    /// 复用 models 层单一权威版本号提取函数
    pub fn extract_version_number(version_id: &str) -> Option<u64> {
        extract_version_number(version_id)
    }

    /// 只读计算下一个自增版本 ID（仅依据 index.next_version_id 与逻辑版本 ID `v{N}`，不对物理目录名做隐式猜测）
    pub fn compute_next_version_id(
        &self,
        _workspace_root: &Path,
        index: &WorkspaceIndex,
    ) -> u64 {
        let mut max_id = index.next_version_id.saturating_sub(1);

        for ver_id in index.versions.keys() {
            if let Some(num) = Self::extract_version_number(ver_id) {
                if num > max_id {
                    max_id = num;
                }
            }
        }

        max_id + 1
    }

    /// 计算并推进下一个自增版本 ID (保证全局单调自增)
    pub fn allocate_next_version_id(
        &self,
        workspace_root: &Path,
        index: &mut WorkspaceIndex,
    ) -> u64 {
        let allocated = self.compute_next_version_id(workspace_root, index);
        index.next_version_id = allocated + 1;
        allocated
    }
}
