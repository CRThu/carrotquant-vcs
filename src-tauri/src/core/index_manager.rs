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
        let temp_name = format!(
            ".{}.tmp_{}_{}",
            INDEX_FILENAME,
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        );
        let temp_path = workspace_root.join(temp_name);

        let yaml_str = serde_yaml::to_string(index)
            .map_err(|e| VcsError::YamlError(format!("序列化 {} 失败: {}", INDEX_FILENAME, e)))?;

        fs::write(&temp_path, yaml_str)?;

        if let Err(e) = fs::rename(&temp_path, &index_path) {
            let _ = fs::remove_file(&temp_path);
            return Err(VcsError::IoError(format!("原子更新 {} 失败: {}", INDEX_FILENAME, e)));
        }

        Ok(())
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

    /// 初始化一个全新的 cqvcs.yaml
    pub fn init_index(
        &self,
        workspace_root: &Path,
        workspace_name: &str,
    ) -> Result<WorkspaceIndex, VcsError> {
        let mut branches = indexmap::IndexMap::new();
        branches.insert("main".to_string(), "".to_string());

        let index = WorkspaceIndex {
            workspace_name: workspace_name.to_string(),
            active_version: None,
            active_branch: "main".to_string(),
            next_version_id: 1,
            metric_display: Some(MetricDisplayConfig::default()),
            branches,
            tags: indexmap::IndexMap::new(),
            versions: HashMap::new(),
        };
        self.write_index(workspace_root, &index)?;
        Ok(index)
    }

    /// 单点权威引用解析：依次支持 HEAD、逻辑 ID (v{N})、唯一物理目录名、tag、非空 branch
    pub fn resolve_ref(index: &WorkspaceIndex, input: &str) -> Result<String, VcsError> {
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

        // 3. 匹配物理目录名（若存在重复目录名则显式报错拒绝歧义）
        let matched_by_name: Vec<&String> = index
            .versions
            .iter()
            .filter(|(_, meta)| meta.name == trimmed)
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

        // 5. 匹配分支指针（空指针分支显式报错）
        if let Some(branch_ver) = index.branches.get(trimmed) {
            if branch_ver.is_empty() {
                return Err(VcsError::InvalidOperation(format!(
                    "分支 '{}' 尚未包含任何版本",
                    trimmed
                )));
            }
            if index.versions.contains_key(branch_ver) {
                return Ok(branch_ver.clone());
            }
            return Err(VcsError::VersionNotFound(format!(
                "分支 '{}' 指向的版本 '{}' 不存在",
                trimmed, branch_ver
            )));
        }

        Err(VcsError::VersionNotFound(format!(
            "未找到版本、目录名、标签或分支: '{}'",
            trimmed
        )))
    }

    /// 单点权威解析版本物理目录名
    pub fn version_dir_name<'a>(version_id: &'a str, meta: &'a VersionMeta) -> &'a str {
        if meta.name.is_empty() {
            version_id
        } else {
            &meta.name
        }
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

    /// 提取指定策略版本的完整详情（包括物理锁定、活跃状态、标签与解析后的指标）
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

        // 解析指标产物（强制校验 source_file 位于版本目录内，防路径穿越）
        let mut metrics = None;
        let metric_source = index
            .metric_display
            .as_ref()
            .map(|m| m.source_file.as_str())
            .unwrap_or("artifacts/metrics.yaml");

        let metric_path = file_ops::resolve_safe_child(&strategy_dir, metric_source)?;
        if metric_path.is_file() {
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
