use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use crate::errors::VcsError;
use crate::models::{
    GlobalConfig, ReindexResponse, VersionMeta, WorkspaceOverview,
};
use super::dag_engine::DagEngine;
use super::index_manager::IndexManager;

/// 多工作区与应用全局上下文管理器
pub struct WorkspaceManager {
    current_workspace: Arc<RwLock<Option<PathBuf>>>,
    pub index_manager: Arc<IndexManager>,
}

impl WorkspaceManager {
    pub fn new() -> Self {
        let mgr = Self {
            current_workspace: Arc::new(RwLock::new(None)),
            index_manager: Arc::new(IndexManager::new()),
        };

        // 尝试从全局配置加载默认工作区
        if let Ok(config) = Self::load_global_config() {
            if let Some(def_ws) = config.default_workspace {
                let p = PathBuf::from(def_ws);
                if p.is_dir() && p.join("index.yaml").is_file() {
                    *mgr.current_workspace.write().unwrap() = Some(p);
                }
            }
        }

        mgr
    }

    /// 获取全局配置文件路径 (~/.carrotquant/vcs/config.yaml)
    pub fn get_global_config_path() -> PathBuf {
        if let Some(home) = dirs::home_dir() {
            home.join(".carrotquant").join("vcs").join("config.yaml")
        } else {
            PathBuf::from(".carrotquant_config.yaml")
        }
    }

    /// 读取全局配置
    pub fn load_global_config() -> Result<GlobalConfig, VcsError> {
        let config_path = Self::get_global_config_path();
        if !config_path.is_file() {
            return Ok(GlobalConfig::default());
        }
        let content = fs::read_to_string(&config_path)?;
        let config: GlobalConfig = serde_yaml::from_str(&content).unwrap_or_default();
        Ok(config)
    }

    /// 保存全局配置
    pub fn save_global_config(config: &GlobalConfig) -> Result<(), VcsError> {
        let config_path = Self::get_global_config_path();
        if let Some(parent) = config_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let yaml_str = serde_yaml::to_string(config)?;
        fs::write(config_path, yaml_str)?;
        Ok(())
    }

    /// 记录最近打开的工作区
    pub fn add_recent_workspace(path_str: &str) -> Result<(), VcsError> {
        let mut config = Self::load_global_config().unwrap_or_default();
        config.recent_workspaces.retain(|p| p != path_str);
        config.recent_workspaces.insert(0, path_str.to_string());
        if config.recent_workspaces.len() > 10 {
            config.recent_workspaces.truncate(10);
        }
        config.default_workspace = Some(path_str.to_string());
        Self::save_global_config(&config)?;
        Ok(())
    }

    /// 获取当前活动工作区根路径
    pub fn get_active_workspace_path(&self) -> Result<PathBuf, VcsError> {
        let guard = self.current_workspace.read().unwrap();
        guard
            .clone()
            .ok_or_else(|| VcsError::WorkspaceNotFound("当前尚未打开任何工作区".to_string()))
    }

    /// 切换/打开指定物理工作区
    pub fn open_workspace(&self, path: &Path) -> Result<WorkspaceOverview, VcsError> {
        fs::create_dir_all(path)?;

        let index_file = path.join("index.yaml");
        if !index_file.is_file() {
            let ws_name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "CarrotQuant-Workspace".to_string());
            self.index_manager.init_index(path, &ws_name)?;
        }

        let path_buf = path.to_path_buf();
        let path_str = path_buf.to_string_lossy().replace('\\', "/");
        let _ = Self::add_recent_workspace(&path_str);

        *self.current_workspace.write().unwrap() = Some(path_buf);
        self.get_overview()
    }

    /// 获取当前工作区概览
    pub fn get_overview(&self) -> Result<WorkspaceOverview, VcsError> {
        let config = Self::load_global_config().unwrap_or_default();
        let guard = self.current_workspace.read().unwrap();

        let ws_path = match guard.as_ref() {
            Some(p) => p.clone(),
            None => {
                return Ok(WorkspaceOverview {
                    active: false,
                    workspace_path: None,
                    workspace: None,
                    dag: None,
                    recent_workspaces: config.recent_workspaces,
                });
            }
        };

        let index = self.index_manager.read_index(&ws_path)?;
        let dag = DagEngine::build_dag_graph(&ws_path, &self.index_manager, &index)?;

        Ok(WorkspaceOverview {
            active: true,
            workspace_path: Some(ws_path.to_string_lossy().replace('\\', "/")),
            workspace: Some(index),
            dag: Some(dag),
            recent_workspaces: config.recent_workspaces,
        })
    }

    /// 物理目录遍历扫描自愈 (Re-Index & Self-Healing)
    pub fn reindex(&self) -> Result<ReindexResponse, VcsError> {
        let ws_path = self.get_active_workspace_path()?;
        let mut index = self.index_manager.read_index(&ws_path)?;

        let mut scanned_count = 0;
        let mut fixed_nodes = 0;
        let mut existing_physical_dirs: HashSet<String> = HashSet::new();

        // 1. 遍历工作区根目录
        for entry in fs::read_dir(&ws_path)?.filter_map(|e| e.ok()) {
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                let dir_name = entry.file_name().to_string_lossy().to_string();

                // 排除系统保留目录（.trash, .backup, .git, .vscode 等隐藏文件夹以及 node_modules）
                if dir_name.starts_with('.') || dir_name == "node_modules" || dir_name == "target" || dir_name == "bin" {
                    continue;
                }

                scanned_count += 1;

                // 检查是否符合规范 v{id}_{name}
                let is_standard = IndexManager::extract_version_number(&dir_name).is_some();
                let actual_ver_id = if is_standard {
                    dir_name.clone()
                } else {
                    // 非标命名自愈：分配自增 ID 并重命名物理目录
                    let next_id = self.index_manager.allocate_next_version_id(&ws_path, &mut index);
                    let new_name = format!("v{}_{}", next_id, dir_name);
                    let new_path = ws_path.join(&new_name);
                    fs::rename(entry.path(), &new_path)?;
                    fixed_nodes += 1;
                    new_name
                };

                existing_physical_dirs.insert(actual_ver_id.clone());

                // 若 index.yaml 缺失该物理版本的记录，则自动补齐
                if !index.versions.contains_key(&actual_ver_id) {
                    index.versions.insert(
                        actual_ver_id.clone(),
                        VersionMeta {
                            parents: Vec::new(),
                            branch: "main".to_string(),
                            title: actual_ver_id.clone(),
                            created_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                            summary: "物理扫描自动纳入".to_string(),
                        },
                    );
                    fixed_nodes += 1;
                }
            }
        }

        // 2. 清洗 index.yaml 中存在但物理文件夹已被删除的悬空节点
        let mut broken_versions = Vec::new();
        for ver_id in index.versions.keys() {
            if !existing_physical_dirs.contains(ver_id) {
                broken_versions.push(ver_id.clone());
            }
        }

        for dead_ver in &broken_versions {
            DagEngine::prune_version(&mut index, dead_ver);
            fixed_nodes += 1;
        }

        // 3. 重新同步 next_version_id
        let _ = self.index_manager.allocate_next_version_id(&ws_path, &mut index);

        // 4. 写回 index.yaml
        self.index_manager.write_index(&ws_path, &index)?;

        Ok(ReindexResponse {
            scanned_count,
            fixed_nodes,
            cleaned_broken_references: broken_versions,
        })
    }
}
