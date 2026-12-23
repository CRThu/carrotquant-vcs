use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::core::branch_service::BranchService;
use crate::core::dag_engine::DagEngine;
use crate::core::file_ops;
use crate::core::index_manager::IndexManager;
use crate::core::lock_manager;
use crate::core::trash_manager::TrashManager;
use crate::errors::VcsError;
use crate::models::{VersionDetail, VersionMeta, WorkspaceIndex};

/// 创建新策略版本的参数
#[derive(Debug, Clone)]
pub struct CreateVersionArgs {
    pub name: String,
    pub title: String,
    pub summary: String,
    pub parent: Option<String>,
    pub branch: String,
    pub is_empty: bool,
    pub expect_head: Option<String>,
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
    pub expect_head: Option<String>,
}

/// 更新策略版本元数据的参数
#[derive(Debug, Clone)]
pub struct UpdateVersionArgs {
    pub name: Option<String>,
    pub title: Option<String>,
    pub summary: Option<String>,
}

/// 策略版本生命周期核心服务（单一内核）
pub struct VersionService;

impl VersionService {
    /// DRY 内部核心：校验名称与分支、创建/克隆目录、原子更新索引并失败回滚
    #[allow(clippy::too_many_arguments)]
    fn commit_new_version(
        ws_path: &Path,
        index_manager: &IndexManager,
        index: &mut WorkspaceIndex,
        default_prefix: &str,
        raw_name: &str,
        raw_title: &str,
        summary: String,
        raw_branch: &str,
        parents: Vec<String>,
        clone_source_dir: Option<&Path>,
    ) -> Result<VersionDetail, VcsError> {
        let next_id = index_manager.allocate_next_version_id(ws_path, index);
        let trimmed_name = raw_name.trim();
        let final_name = if trimmed_name.is_empty() {
            format!("{}_v{}", default_prefix, next_id)
        } else {
            file_ops::validate_version_name(trimmed_name)?;
            trimmed_name.to_string()
        };

        let target_branch = if raw_branch.trim().is_empty() {
            index.active_branch.clone()
        } else {
            raw_branch.trim().to_string()
        };
        BranchService::validate_branch_name(&target_branch)?;
        Self::verify_branch_head(index, &target_branch, &parents)?;

        let target_dir = file_ops::resolve_safe_child(ws_path, &final_name)?;
        if target_dir.exists() {
            return Err(VcsError::VersionAlreadyExists(format!(
                "目录 '{}' 已存在，请指定不同的版本名称",
                final_name
            )));
        }

        let new_ver_id = format!("v{}", next_id);
        let final_title = if raw_title.trim().is_empty() {
            format!("未命名版本v{}", next_id)
        } else {
            raw_title.trim().to_string()
        };

        let ignore_matcher = file_ops::load_vcsignore(ws_path);
        match clone_source_dir {
            Some(src_dir) => file_ops::clone_version_dir(src_dir, &target_dir, &ignore_matcher)?,
            None => file_ops::create_empty_version_dir(&target_dir)?,
        }

        let meta = VersionMeta {
            name: final_name,
            parents,
            branch: target_branch.clone(),
            title: final_title,
            created_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            summary,
        };

        index.versions.insert(new_ver_id.clone(), meta);
        index.branches.insert(target_branch.clone(), new_ver_id.clone());
        index.active_branch = target_branch;
        index.active_version = Some(new_ver_id.clone());

        if let Err(e) = index_manager.write_index_atomic(ws_path, index) {
            let _ = fs::remove_dir_all(&target_dir);
            return Err(e);
        }

        index_manager.get_version_detail(ws_path, index, &new_ver_id)
    }

    /// 判断 target 是否等于或为任一 start 节点的 DAG 祖先
    fn is_branch_head_reachable(
        index: &WorkspaceIndex,
        branch_head: &str,
        starts: &[String],
    ) -> bool {
        let mut stack: Vec<&str> = starts.iter().map(String::as_str).collect();
        let mut visited: HashSet<&str> = HashSet::new();
        while let Some(curr) = stack.pop() {
            if curr == branch_head {
                return true;
            }
            if !visited.insert(curr) {
                continue;
            }
            if let Some(meta) = index.versions.get(curr) {
                for p in &meta.parents {
                    stack.push(p.as_str());
                }
            }
        }
        false
    }

    /// 锁内分支防回拨校验：若目标分支已存在且指向非空节点，新版本须继承该节点（直接父节点或祖先，兼容菱形合并）
    fn verify_branch_head(
        index: &WorkspaceIndex,
        target_branch: &str,
        parents: &[String],
    ) -> Result<(), VcsError> {
        if let Some(branch_head) = index.branches.get(target_branch) {
            if !branch_head.is_empty() && !Self::is_branch_head_reachable(index, branch_head, parents) {
                return Err(VcsError::InvalidOperation(format!(
                    "父版本未包含分支 '{}' 的最新节点 ('{}')，直接提交会回拨分支指针；请指定新分支 (-b/--branch) 或切回 '{}'",
                    target_branch, branch_head, branch_head
                )));
            }
        }
        Ok(())
    }

    /// 锁内乐观并发校验：若指定 expect_head，必须与当前 active_version 一致
    fn verify_expect_head(
        index: &WorkspaceIndex,
        expect_head: Option<&str>,
    ) -> Result<(), VcsError> {
        let Some(raw_expected) = expect_head.map(str::trim).filter(|s| !s.is_empty()) else {
            return Ok(());
        };
        let expected_id = IndexManager::resolve_ref(index, raw_expected)?;
        let actual_id = index.active_version.as_deref();
        if actual_id != Some(expected_id.as_str()) {
            return Err(VcsError::InvalidOperation(format!(
                "HEAD 并发冲突：预期 '{}' ({})，实际为 '{}'",
                raw_expected,
                expected_id,
                actual_id.unwrap_or("(空)")
            )));
        }
        Ok(())
    }

    /// 提交创建新版本（支持基于当前 HEAD 派生、指定历史版本派生或创建空目录版本）
    pub fn create_version(
        ws_path: &Path,
        index_manager: &IndexManager,
        args: CreateVersionArgs,
    ) -> Result<VersionDetail, VcsError> {
        index_manager.with_workspace_lock(ws_path, || {
            let mut index = index_manager.read_index(ws_path)?;
            Self::verify_expect_head(&index, args.expect_head.as_deref())?;

            let parents = match &args.parent {
                Some(p_ref) if !p_ref.trim().is_empty() => {
                    let resolved = IndexManager::resolve_ref(&index, p_ref)?;
                    vec![resolved]
                }
                _ => Vec::new(),
            };

            let clone_src = if args.is_empty || parents.is_empty() {
                None
            } else {
                let parent_meta = index.versions.get(&parents[0]).unwrap();
                let parent_dir = IndexManager::resolve_version_dir(ws_path, &parents[0], parent_meta)?;
                if !parent_dir.is_dir() {
                    return Err(VcsError::VersionNotFound(format!(
                        "父版本 '{}' 物理目录不存在: {:?}",
                        parents[0], parent_dir
                    )));
                }
                Some(parent_dir)
            };

            Self::commit_new_version(
                ws_path,
                index_manager,
                &mut index,
                "strategy",
                &args.name,
                &args.title,
                args.summary,
                &args.branch,
                parents,
                clone_src.as_deref(),
            )
        })
    }

    /// 多父分支合并创建新版本（锁内乐观并发校验、父节点解析与去重）
    pub fn merge_versions(
        ws_path: &Path,
        index_manager: &IndexManager,
        args: MergeVersionsArgs,
    ) -> Result<VersionDetail, VcsError> {
        index_manager.with_workspace_lock(ws_path, || {
            let mut index = index_manager.read_index(ws_path)?;
            Self::verify_expect_head(&index, args.expect_head.as_deref())?;

            if args.parents.len() < 2 {
                return Err(VcsError::InvalidOperation(
                    "合并操作至少需要两个不同的父版本".to_string(),
                ));
            }

            // 按首次出现顺序解析引用并去重，防止生成重复 DAG Edge ID
            let mut seen = HashSet::new();
            let mut deduped_parents = Vec::new();
            for p in args.parents {
                let resolved = IndexManager::resolve_ref(&index, &p)?;
                if seen.insert(resolved.clone()) {
                    deduped_parents.push(resolved);
                }
            }

            if deduped_parents.len() < 2 {
                return Err(VcsError::InvalidOperation(
                    "合并操作至少需要两个不同的父版本".to_string(),
                ));
            }

            let seed_id = match args.seed_parent.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(raw_seed) => IndexManager::resolve_ref(&index, raw_seed)?,
                None => deduped_parents[0].clone(),
            };
            if !deduped_parents.contains(&seed_id) {
                return Err(VcsError::InvalidOperation(format!(
                    "seed 版本 '{}' 必须属于合并父版本 {:?} 之一",
                    seed_id, deduped_parents
                )));
            }
            let seed_meta = index
                .versions
                .get(&seed_id)
                .ok_or_else(|| VcsError::VersionNotFound(seed_id.clone()))?;
            let seed_dir = IndexManager::resolve_version_dir(ws_path, &seed_id, seed_meta)?;
            if !seed_dir.is_dir() {
                return Err(VcsError::VersionNotFound(format!(
                    "seed 版本 '{}' 物理目录不存在: {:?}",
                    seed_id, seed_dir
                )));
            }

            // 前置校验目标名称与分支，避免非法输入产生副作用
            let raw_name = args.name.trim();
            if !raw_name.is_empty() {
                file_ops::validate_version_name(raw_name)?;
                let target_dir = file_ops::resolve_safe_child(ws_path, raw_name)?;
                if target_dir.exists() {
                    return Err(VcsError::VersionAlreadyExists(format!(
                        "目录 '{}' 已存在，请指定不同的版本名称",
                        raw_name
                    )));
                }
            }
            let target_branch = if args.branch.trim().is_empty() {
                index.active_branch.clone()
            } else {
                args.branch.trim().to_string()
            };
            BranchService::validate_branch_name(&target_branch)?;

            Self::commit_new_version(
                ws_path,
                index_manager,
                &mut index,
                "merge",
                raw_name,
                &args.title,
                args.summary,
                &target_branch,
                deduped_parents,
                Some(&seed_dir),
            )
        })
    }

    /// 更新策略版本元数据（含物理目录原子重命名与 Windows 大小写重命名支持）
    pub fn update_version_meta(
        ws_path: &Path,
        index_manager: &IndexManager,
        version_id: &str,
        args: UpdateVersionArgs,
    ) -> Result<VersionDetail, VcsError> {
        index_manager.with_workspace_lock(ws_path, || {
            let mut index = index_manager.read_index(ws_path)?;

            let meta = index
                .versions
                .get_mut(version_id)
                .ok_or_else(|| VcsError::VersionNotFound(version_id.to_string()))?;

            let old_name = IndexManager::version_dir_name(version_id, meta).to_string();
            let old_dir = IndexManager::resolve_version_dir(ws_path, version_id, meta)?;

            if lock_manager::is_locked(&old_dir) {
                return Err(VcsError::VersionLocked(version_id.to_string()));
            }

            // 跟踪物理重命名状态以便写索引失败时逆向回滚
            let mut renamed_from_to: Option<(std::path::PathBuf, std::path::PathBuf)> = None;

            if let Some(new_name_raw) = args.name {
                let new_name = new_name_raw.trim().to_string();
                if !new_name.is_empty() && new_name != meta.name {
                    file_ops::validate_version_name(&new_name)?;
                    let new_dir = file_ops::resolve_safe_child(ws_path, &new_name)?;
                    let is_case_only = old_name.eq_ignore_ascii_case(&new_name);

                    if !is_case_only && new_dir.exists() {
                        return Err(VcsError::VersionAlreadyExists(format!(
                            "工作区中已存在同名目录 '{}'，无法重命名",
                            new_name
                        )));
                    }

                    if old_dir.is_dir() {
                        if is_case_only {
                            // Windows 大小写不敏感文件系统：经由唯一临时路径中转完成重命名
                            let temp_dir = {
                                let t = file_ops::create_temp_dir_sibling(ws_path, "rename")?;
                                t.path().to_path_buf()
                            };
                            fs::rename(&old_dir, &temp_dir).map_err(|e| {
                                VcsError::InvalidOperation(format!(
                                    "策略目录重命名失败，目录或内部文件可能正被外部程序占用: {}",
                                    e
                                ))
                            })?;
                            if let Err(e) = fs::rename(&temp_dir, &new_dir) {
                                let _ = fs::rename(&temp_dir, &old_dir);
                                return Err(VcsError::InvalidOperation(format!(
                                    "策略目录重命名失败: {}",
                                    e
                                )));
                            }
                        } else {
                            fs::rename(&old_dir, &new_dir).map_err(|e| {
                                VcsError::InvalidOperation(format!(
                                    "策略目录重命名失败，目录或内部文件可能正被外部程序占用: {}",
                                    e
                                ))
                            })?;
                        }
                        renamed_from_to = Some((old_dir, new_dir));
                    }
                    meta.name = new_name;
                }
            }

            if let Some(t) = args.title {
                meta.title = t;
            }
            if let Some(s) = args.summary {
                meta.summary = s;
            }

            if let Err(e) = index_manager.write_index_atomic(ws_path, &index) {
                if let Some((orig, curr)) = renamed_from_to {
                    if orig
                        .file_name()
                        .and_then(|n| n.to_str())
                        .zip(curr.file_name().and_then(|n| n.to_str()))
                        .map(|(a, b)| a.eq_ignore_ascii_case(b))
                        .unwrap_or(false)
                    {
                        if let Ok(t) = file_ops::create_temp_dir_sibling(ws_path, "rollback") {
                            let temp_dir = t.path().to_path_buf();
                            drop(t);
                            if fs::rename(&curr, &temp_dir).is_ok() {
                                let _ = fs::rename(&temp_dir, &orig);
                            }
                        }
                    } else {
                        let _ = fs::rename(&curr, &orig);
                    }
                }
                return Err(e);
            }

            index_manager.get_version_detail(ws_path, &index, version_id)
        })
    }

    /// 安全删除策略版本（锁定检查、移入回收站、祖父血统桥接，失败完整回滚）
    pub fn delete_version(
        ws_path: &Path,
        index_manager: &IndexManager,
        version_id: &str,
    ) -> Result<(), VcsError> {
        index_manager.with_workspace_lock(ws_path, || {
            let mut index = index_manager.read_index(ws_path)?;

            let meta = index
                .versions
                .get(version_id)
                .cloned()
                .ok_or_else(|| VcsError::VersionNotFound(version_id.to_string()))?;

            let strategy_dir = IndexManager::resolve_version_dir(ws_path, version_id, &meta)?;
            if lock_manager::is_locked(&strategy_dir) {
                return Err(VcsError::VersionLocked(format!(
                    "策略版本 '{}' 已被物理锁定，严禁删除。请先解锁再执行删除",
                    version_id
                )));
            }

            // 1. 物理移入回收站（支持失败回滚与后续恢复）
            TrashManager::move_to_trash(ws_path, version_id, &meta)?;

            // 2. 依赖自动清洗与祖父血统平滑桥接
            DagEngine::prune_version(&mut index, version_id);

            if let Err(e) = index_manager.write_index_atomic(ws_path, &index) {
                let _ = TrashManager::rollback_move_to_trash(ws_path, version_id, &meta);
                return Err(e);
            }

            Ok(())
        })
    }

    /// 从回收站原子还原版本（写索引成功后才清理 sidecar，失败回滚目录）
    pub fn restore_version(
        ws_path: &Path,
        index_manager: &IndexManager,
        version_id: &str,
    ) -> Result<VersionMeta, VcsError> {
        index_manager.with_workspace_lock(ws_path, || {
            let mut index = index_manager.read_index(ws_path)?;
            let meta = TrashManager::restore_from_trash(ws_path, version_id, &mut index)?;
            if let Err(e) = index_manager.write_index_atomic(ws_path, &index) {
                let _ = TrashManager::rollback_restore(ws_path, version_id, &meta);
                return Err(e);
            }
            TrashManager::finalize_restore(ws_path, version_id);
            Ok(meta)
        })
    }

    /// 激活指定版本为当前活动 HEAD
    pub fn activate_version(
        ws_path: &Path,
        index_manager: &IndexManager,
        version_id: &str,
    ) -> Result<(), VcsError> {
        index_manager.mutate_index(ws_path, |index| {
            let meta = index
                .versions
                .get(version_id)
                .ok_or_else(|| VcsError::VersionNotFound(version_id.to_string()))?;

            index.active_version = Some(version_id.to_string());
            index.active_branch = meta.branch.clone();
            Ok(())
        })
    }
}
