use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use regex::Regex;

use crate::errors::VcsError;
use crate::models::{
    MetricDisplayConfig, VersionDetail, WorkspaceIndex,
};
use super::lock_manager;

/// 全局索引管理器（线程安全文件写入锁保护）
pub struct IndexManager {
    write_lock: Mutex<()>,
}

impl IndexManager {
    pub fn new() -> Self {
        Self {
            write_lock: Mutex::new(()),
        }
    }

    /// 读取 workspace 根目录下的 index.yaml
    pub fn read_index(&self, workspace_root: &Path) -> Result<WorkspaceIndex, VcsError> {
        let index_path = workspace_root.join("index.yaml");
        if !index_path.is_file() {
            return Err(VcsError::WorkspaceNotFound(format!(
                "未在 {:?} 找到 index.yaml 文件",
                workspace_root
            )));
        }

        let content = fs::read_to_string(&index_path)?;
        let index: WorkspaceIndex = serde_yaml::from_str(&content).map_err(|e| {
            VcsError::YamlError(format!("解析 index.yaml 失败 (请检查 YAML 语法): {}", e))
        })?;

        Ok(index)
    }

    /// 原子写入 index.yaml（写入临时文件后 rename，杜绝断电/并发损坏）
    pub fn write_index(&self, workspace_root: &Path, index: &WorkspaceIndex) -> Result<(), VcsError> {
        let _guard = self.write_lock.lock().unwrap();

        let index_path = workspace_root.join("index.yaml");
        let temp_name = format!(
            "index.yaml.tmp_{}_{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        );
        let temp_path = workspace_root.join(temp_name);

        let yaml_str = serde_yaml::to_string(index).map_err(|e| {
            VcsError::YamlError(format!("序列化 index.yaml 失败: {}", e))
        })?;

        fs::write(&temp_path, yaml_str)?;

        if let Err(e) = fs::rename(&temp_path, &index_path) {
            let _ = fs::remove_file(&temp_path);
            return Err(VcsError::IoError(format!("原子更新 index.yaml 失败: {}", e)));
        }

        Ok(())
    }

    /// 初始化一个全新的 index.yaml
    pub fn init_index(&self, workspace_root: &Path, workspace_name: &str) -> Result<WorkspaceIndex, VcsError> {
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

        let dir_name = if meta.name.is_empty() {
            version_id
        } else {
            &meta.name
        };
        let strategy_dir = workspace_root.join(dir_name);
        let is_locked = lock_manager::is_locked(&strategy_dir);
        let is_active = index.active_version.as_deref() == Some(version_id);

        // 收集该版本的标签
        let mut tags = Vec::new();
        for (tag_name, target_ver) in &index.tags {
            if target_ver == version_id {
                tags.push(tag_name.clone());
            }
        }

        // 解析指标产物
        let mut metrics = None;
        let metric_source = index
            .metric_display
            .as_ref()
            .map(|m| m.source_file.as_str())
            .unwrap_or("artifacts/metrics.yaml");

        let metric_path = strategy_dir.join(metric_source);
        if metric_path.is_file() {
            if let Ok(content) = fs::read_to_string(&metric_path) {
                if let Ok(val) = serde_yaml::from_str::<serde_json::Value>(&content) {
                    metrics = Some(val);
                } else if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
                    metrics = Some(val);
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

    /// 从版本 ID 字符串提取自增数字（如 "v4_combo_merge" -> 4）
    pub fn extract_version_number(version_id: &str) -> Option<u64> {
        let re = Regex::new(r"^v(\d+)(?:_.*)?$").ok()?;
        let caps = re.captures(version_id)?;
        caps.get(1)?.as_str().parse::<u64>().ok()
    }

    /// 只读计算下一个自增版本 ID（扫描 index.yaml 与磁盘实体目录，保证全局单调递增）
    pub fn compute_next_version_id(
        &self,
        workspace_root: &Path,
        index: &WorkspaceIndex,
    ) -> u64 {
        let mut max_id = index.next_version_id.saturating_sub(1);

        // 1. 扫描 index.yaml 中所有已知版本
        for ver_id in index.versions.keys() {
            if let Some(num) = Self::extract_version_number(ver_id) {
                if num > max_id {
                    max_id = num;
                }
            }
        }

        // 2. 扫描磁盘工作区根目录下的所有实体目录
        if let Ok(entries) = fs::read_dir(workspace_root) {
            for entry in entries.filter_map(|e| e.ok()) {
                if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    let dir_name = entry.file_name().to_string_lossy().to_string();
                    if dir_name.starts_with('.') || dir_name == "node_modules" || dir_name == "target" || dir_name == "bin" {
                        continue;
                    }
                    if let Some(num) = Self::extract_version_number(&dir_name) {
                        if num > max_id {
                            max_id = num;
                        }
                    }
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
