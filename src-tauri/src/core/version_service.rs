use std::path::Path;

use crate::core::backup_engine::BackupEngine;
use crate::core::dag_engine::DagEngine;
use crate::core::file_ops;
use crate::core::index_manager::IndexManager;
use crate::core::lock_manager;
use crate::core::trash_manager::TrashManager;
use crate::errors::VcsError;
use crate::models::{VersionDetail, VersionMeta};

/// 创建新策略版本的参数
#[derive(Debug, Clone)]
pub struct CreateVersionArgs {
    pub name: String,
    pub title: String,
    pub summary: String,
    pub parent: Option<String>,
    pub branch: String,
    pub is_empty: bool,
}

/// 合并多父分支版本的参数
#[derive(Debug, Clone)]
pub struct MergeVersionsArgs {
    pub name: String,
    pub title: String,
    pub summary: String,
    pub parents: Vec<String>,
    pub branch: String,
    pub seed_parent: Option<String>,
}

/// 策略版本生命周期核心服务（单一内核）
pub struct VersionService;

impl VersionService {
    /// 提交创建新版本（支持基于当前HEAD派生、指定历史版本派生或创建初始模板）
    pub fn create_version(
        ws_path: &Path,
        index_manager: &IndexManager,
        args: CreateVersionArgs,
    ) -> Result<VersionDetail, VcsError> {
        let mut index = index_manager.read_index(ws_path)?;

        let next_id = index_manager.allocate_next_version_id(ws_path, &mut index);
        let raw_name = args.name.trim();
        let final_name = if raw_name.is_empty() {
            format!("strategy_v{}", next_id)
        } else {
            file_ops::validate_version_name(raw_name)?;
            raw_name.to_string()
        };

        let target_dir = ws_path.join(&final_name);
        if target_dir.exists() {
            return Err(VcsError::InvalidOperation(format!(
                "目录 '{}' 已存在，请指定不同的版本名称",
                final_name
            )));
        }

        let new_ver_id = format!("v{}", next_id);

        let final_title = if args.title.trim().is_empty() {
            format!("未命名版本v{}", next_id)
        } else {
            args.title.trim().to_string()
        };

        let ignore_rules = file_ops::load_vcsignore(ws_path);

        let parents = match &args.parent {
            Some(p_id) if !p_id.is_empty() => {
                if !index.versions.contains_key(p_id) {
                    return Err(VcsError::VersionNotFound(p_id.clone()));
                }
                vec![p_id.clone()]
            }
            _ => Vec::new(),
        };

        if args.is_empty || parents.is_empty() {
            file_ops::create_version_skeleton(&target_dir, &final_title, &args.summary)?;
        } else {
            let parent_meta = index.versions.get(&parents[0]).unwrap();
            let parent_dir_name = if parent_meta.name.is_empty() {
                &parents[0]
            } else {
                &parent_meta.name
            };
            let parent_dir = ws_path.join(parent_dir_name);
            if parent_dir.is_dir() {
                file_ops::clone_version_dir(&parent_dir, &target_dir, &ignore_rules)?;
            } else {
                file_ops::create_version_skeleton(&target_dir, &final_title, &args.summary)?;
            }
        }

        let target_branch = if args.branch.trim().is_empty() {
            index.active_branch.clone()
        } else {
            args.branch.trim().to_string()
        };

        let meta = VersionMeta {
            name: final_name,
            parents,
            branch: target_branch.clone(),
            title: final_title,
            created_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            summary: args.summary,
        };

        index.versions.insert(new_ver_id.clone(), meta);
        index.branches.insert(target_branch.clone(), new_ver_id.clone());
        index.active_branch = target_branch;
        index.active_version = Some(new_ver_id.clone());

        index_manager.write_index(ws_path, &index)?;
        let detail = index_manager.get_version_detail(ws_path, &index, &new_ver_id)?;
        Ok(detail)
    }

    /// 多父分支合并创建新版本
    pub fn merge_versions(
        ws_path: &Path,
        index_manager: &IndexManager,
        args: MergeVersionsArgs,
    ) -> Result<VersionDetail, VcsError> {
        let mut index = index_manager.read_index(ws_path)?;

        if args.parents.len() < 2 {
            return Err(VcsError::InvalidOperation(
                "合并操作至少需要指定两个父版本".to_string(),
            ));
        }

        for p_id in &args.parents {
            if !index.versions.contains_key(p_id) {
                return Err(VcsError::VersionNotFound(p_id.clone()));
            }
        }

        // 自动触发合并前全库快照备份
        let _ = BackupEngine::create_backup(ws_path, &index.workspace_name, Some("合并前自动快照"));

        let next_id = index_manager.allocate_next_version_id(ws_path, &mut index);
        let raw_name = args.name.trim();
        let final_name = if raw_name.is_empty() {
            format!("merge_v{}", next_id)
        } else {
            file_ops::validate_version_name(raw_name)?;
            raw_name.to_string()
        };

        let target_dir = ws_path.join(&final_name);
        if target_dir.exists() {
            return Err(VcsError::InvalidOperation(format!(
                "目录 '{}' 已存在，请指定不同的版本名称",
                final_name
            )));
        }

        let new_ver_id = format!("v{}", next_id);

        let final_title = if args.title.trim().is_empty() {
            format!("未命名版本v{}", next_id)
        } else {
            args.title.trim().to_string()
        };

        let ignore_rules = file_ops::load_vcsignore(ws_path);

        let seed_id = args.seed_parent.as_ref().unwrap_or(&args.parents[0]);
        let seed_meta = index.versions.get(seed_id);
        let seed_dir_name = seed_meta
            .map(|m| if m.name.is_empty() { seed_id.as_str() } else { m.name.as_str() })
            .unwrap_or(seed_id.as_str());
        let seed_dir = ws_path.join(seed_dir_name);
        if seed_dir.is_dir() {
            file_ops::clone_version_dir(&seed_dir, &target_dir, &ignore_rules)?;
        } else {
            file_ops::create_version_skeleton(&target_dir, &final_title, &args.summary)?;
        }

        let target_branch = if args.branch.trim().is_empty() {
            index.active_branch.clone()
        } else {
            args.branch.trim().to_string()
        };

        let meta = VersionMeta {
            name: final_name,
            parents: args.parents,
            branch: target_branch.clone(),
            title: final_title,
            created_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            summary: args.summary,
        };

        index.versions.insert(new_ver_id.clone(), meta);
        index.branches.insert(target_branch.clone(), new_ver_id.clone());
        index.active_branch = target_branch;
        index.active_version = Some(new_ver_id.clone());

        index_manager.write_index(ws_path, &index)?;
        let detail = index_manager.get_version_detail(ws_path, &index, &new_ver_id)?;
        Ok(detail)
    }

    /// 安全删除策略版本（锁定检查、快照灾备、移入回收站、祖父血统桥接）
    pub fn delete_version(
        ws_path: &Path,
        index_manager: &IndexManager,
        version_id: &str,
    ) -> Result<(), VcsError> {
        let mut index = index_manager.read_index(ws_path)?;

        let meta = index
            .versions
            .get(version_id)
            .cloned()
            .ok_or_else(|| VcsError::VersionNotFound(version_id.to_string()))?;

        let dir_name = if meta.name.is_empty() {
            version_id
        } else {
            &meta.name
        };
        let strategy_dir = ws_path.join(dir_name);
        if lock_manager::is_locked(&strategy_dir) {
            return Err(VcsError::VersionLocked(format!(
                "策略版本 '{}' 已被物理锁定，严禁删除。请先解锁再执行删除",
                version_id
            )));
        }

        // 1. 自动快照灾备
        let _ = BackupEngine::create_backup(
            ws_path,
            &index.workspace_name,
            Some(&format!("删除版本 {} 前自动快照", version_id)),
        );

        // 2. 物理移入回收站
        TrashManager::move_to_trash(ws_path, version_id, &meta)?;

        // 3. 依赖自动清洗与祖父血统平滑桥接
        DagEngine::prune_version(&mut index, version_id);

        index_manager.write_index(ws_path, &index)?;
        Ok(())
    }

    /// 激活指定版本为当前活动 HEAD
    pub fn activate_version(
        ws_path: &Path,
        index_manager: &IndexManager,
        version_id: &str,
    ) -> Result<(), VcsError> {
        let mut index = index_manager.read_index(ws_path)?;

        let meta = index
            .versions
            .get(version_id)
            .ok_or_else(|| VcsError::VersionNotFound(version_id.to_string()))?;

        index.active_version = Some(version_id.to_string());
        index.active_branch = meta.branch.clone();

        index_manager.write_index(ws_path, &index)?;
        Ok(())
    }
}
