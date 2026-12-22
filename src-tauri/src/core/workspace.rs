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
        let normalized = path_str.replace('\\', "/");
        config.recent_workspaces.retain(|p| p.replace('\\', "/") != normalized);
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
        let mut config = Self::load_global_config().unwrap_or_default();
        if let Some(target) = path_opt {
            let normalized_target = target.replace('\\', "/");
            config.recent_workspaces.retain(|p| p.replace('\\', "/") != normalized_target);
        } else if clean_invalid {
            config.recent_workspaces.retain(|p| {
                let path = PathBuf::from(p);
                path.is_dir() && path.join("index.yaml").is_file()
            });
        } else {
            // 清空全部
            config.recent_workspaces.clear();
        }
        Self::save_global_config(&config)?;
        Ok(config.recent_workspaces)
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

            let ignore_path = path.join(".vcsignore");
            if !ignore_path.exists() {
                let default_ignore = "# CarrotQuant VCS 忽略规则\n__pycache__/\n*.pyc\n.ipynb_checkpoints/\n.DS_Store\n*.tmp\n";
                let _ = fs::write(&ignore_path, default_ignore);
            }
        }

        let path_buf = path.to_path_buf();
        let path_str = path_buf.to_string_lossy().replace('\\', "/");
        let _ = Self::add_recent_workspace(&path_str);

        *self.current_workspace.write().unwrap() = Some(path_buf);
        self.get_overview()
    }

    /// 关闭当前工作区，重置为未激活状态并返回空态概览
    pub fn close_workspace(&self) -> Result<WorkspaceOverview, VcsError> {
        *self.current_workspace.write().unwrap() = None;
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

        // 1. 遍历工作区根目录，收集所有有效物理目录及其实际物理修改时间
        let mut dir_entries: Vec<(String, std::time::SystemTime)> = Vec::new();
        for entry in fs::read_dir(&ws_path)?.filter_map(|e| e.ok()) {
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                let dir_name = entry.file_name().to_string_lossy().to_string();

                // 排除系统保留目录（.trash, .backup, .git, .vscode 等隐藏文件夹以及 node_modules, target, bin）
                if dir_name.starts_with('.') || dir_name == "node_modules" || dir_name == "target" || dir_name == "bin" {
                    continue;
                }

                scanned_count += 1;
                existing_physical_dirs.insert(dir_name.clone());

                let mtime = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                dir_entries.push((dir_name, mtime));
            }
        }

        // 按照物理修改时间升序排序（最早的在最前，最晚的在最后）；时间相同时按目录名自然排序
        dir_entries.sort_by(|(name_a, time_a), (name_b, time_b)| {
            time_a.cmp(time_b).then_with(|| name_a.cmp(name_b))
        });

        // 核心统一状态机游标 (Unified Cursor State Machine):
        // 初始游标继承当前工作区检出的 HEAD 版本 (若为空仓则为 None)
        let mut cursor_head = index.active_version.clone();
        let mut newly_added_versions = Vec::new();

        for (dir_name, mtime) in dir_entries {
            // 检查 index.yaml 中是否已有版本匹配此物理目录
            let matched_ver_id = index.versions.iter().find_map(|(id, meta)| {
                if (!meta.name.is_empty() && meta.name == dir_name) || *id == dir_name {
                    Some(id.clone())
                } else {
                    None
                }
            });

            if let Some(vid) = matched_ver_id {
                // 已登记的物理目录：仅自愈非标物理绑定，并将游标同步推进
                if let Some(meta) = index.versions.get_mut(&vid) {
                    if meta.name.is_empty() {
                        meta.name = dir_name.clone();
                        fixed_nodes += 1;
                    }
                }
                // 若此前无活跃版本（如首轮扫描冷启动），同步游标以便后续未登记目录自然承接演进
                if cursor_head.is_none() {
                    cursor_head = Some(vid);
                }
            } else {
                // 未登记的物理目录：自动分配自增逻辑 ID 并纳入 index.yaml
                let next_id = self.index_manager.allocate_next_version_id(&ws_path, &mut index);
                let new_ver_id = format!("v{}", next_id);

                let created_at_str = chrono::DateTime::<chrono::Local>::from(mtime)
                    .format("%Y-%m-%d %H:%M:%S")
                    .to_string();

                // 统一父节点推导法则：
                // 若游标存在，自然承接游标为父版本；若游标为空（从零起步的基底状态），则为根节点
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

                // 游标随新版本顺延推进，支持批量新物理目录自然依次串联
                cursor_head = Some(new_ver_id.clone());
                newly_added_versions.push(new_ver_id);
                fixed_nodes += 1;
            }
        }

        // 2. 清洗 index.yaml 中存在但物理文件夹已被删除的悬空节点
        let mut broken_versions = Vec::new();
        for (ver_id, meta) in &index.versions {
            let physical_name = if meta.name.is_empty() {
                ver_id
            } else {
                &meta.name
            };
            if !existing_physical_dirs.contains(physical_name) {
                broken_versions.push(ver_id.clone());
            }
        }

        for dead_ver in &broken_versions {
            DagEngine::prune_version(&mut index, dead_ver);
            fixed_nodes += 1;
        }

        // 3. 重新同步 next_version_id（仅对齐 max_id + 1，不额外消耗流水号）
        index.next_version_id = self.index_manager.compute_next_version_id(&ws_path, &index);

        // 4. 指针与活跃版本推进（单一自洽逻辑）
        if let Some(latest_added) = newly_added_versions.last() {
            // 只要本次有新版本纳入（无论是冷启动首次纳入，还是日常增量拷入），统一推进 HEAD 与当前分支指针
            index.active_version = Some(latest_added.clone());
            index.branches.insert(index.active_branch.clone(), latest_added.clone());
        } else if index.active_version.is_none() {
            // 若原本无活跃版本且未新增目录，平滑将游标指向的版本激活
            if let Some(c) = cursor_head {
                if index.versions.contains_key(&c) {
                    index.active_version = Some(c.clone());
                    index.branches.insert(index.active_branch.clone(), c);
                }
            }
        }

        // 5. 写回 index.yaml
        self.index_manager.write_index(&ws_path, &index)?;

        Ok(ReindexResponse {
            scanned_count,
            fixed_nodes,
            cleaned_broken_references: broken_versions,
        })
    }
}
