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
            file_ops::generate_unique_version_name(ws_path, index)?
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

        IndexManager::ensure_version_name_unique(index, &final_name, None)?;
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
            created_at: file_ops::format_now(),
            summary,
        };

        index.versions.insert(new_ver_id.clone(), meta);
        index.branches.insert(target_branch.clone(), new_ver_id.clone());
        index.active_branch = target_branch;
        index.active_version = Some(new_ver_id.clone());

        if let Err(e) = index_manager.write_index_atomic(ws_path, index) {
            if let Err(rb_err) = fs::remove_dir_all(&target_dir) {
                tracing::error!(
                    "创建版本写索引失败且回滚删除目录失败 ({:?}): {}",
                    target_dir, rb_err
                );
                return Err(VcsError::IoError(format!(
                    "更新索引失败 ({}) 且回滚清理目录 {:?} 失败: {}",
                    e, target_dir, rb_err
                )));
            }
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
            return Err(VcsError::HeadConflict(format!(
                "HEAD 并发冲突：预期 '{}' ({})，实际为 '{}'",
                raw_expected,
                expected_id,
                actual_id.unwrap_or("(空)")
            )));
        }
        Ok(())
    }

    /// 锁内执行版本创建的核心实现（default_to_active_parent 为 true 时，parent 为 None 则取当前 active_version）
    fn create_version_locked(
        ws_path: &Path,
        index_manager: &IndexManager,
        args: CreateVersionArgs,
        default_to_active_parent: bool,
    ) -> Result<VersionDetail, VcsError> {
        let mut index = index_manager.read_index(ws_path)?;
        Self::verify_expect_head(&index, args.expect_head.as_deref())?;

        let parents = match &args.parent {
            Some(p_ref) if !p_ref.trim().is_empty() => {
                let resolved = IndexManager::resolve_ref(&index, p_ref)?;
                vec![resolved]
            }
            _ if default_to_active_parent && !args.is_empty => {
                index.active_version.clone().into_iter().collect()
            }
            _ => Vec::new(),
        };

        let clone_src = if args.is_empty || parents.is_empty() {
            None
        } else {
            let parent_meta = index
                .versions
                .get(&parents[0])
                .ok_or_else(|| VcsError::VersionNotFound(parents[0].clone()))?;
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
            &args.name,
            &args.title,
            args.summary,
            &args.branch,
            parents,
            clone_src.as_deref(),
        )
    }

    /// 提交创建新版本（支持基于当前 HEAD 派生、指定历史版本派生或创建空目录版本）
    pub fn create_version(
        ws_path: &Path,
        index_manager: &IndexManager,
        args: CreateVersionArgs,
    ) -> Result<VersionDetail, VcsError> {
        index_manager.with_workspace_lock(ws_path, || {
            Self::create_version_locked(ws_path, index_manager, args, false)
        })
    }

    /// CLI 专用提交入口：锁内自动回退使用 active_version 作为父版本（消除锁外 TOCTOU）
    pub fn create_version_from_active(
        ws_path: &Path,
        index_manager: &IndexManager,
        args: CreateVersionArgs,
    ) -> Result<VersionDetail, VcsError> {
        index_manager.with_workspace_lock(ws_path, || {
            Self::create_version_locked(ws_path, index_manager, args, true)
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

            Self::commit_new_version(
                ws_path,
                index_manager,
                &mut index,
                &args.name,
                &args.title,
                args.summary,
                &args.branch,
                deduped_parents,
                Some(&seed_dir),
            )
        })
    }

    /// 单点大小写安全重命名（Windows 下经由同目录临时路径两阶段中转，失败时精确报告实际所在路径）
    fn rename_dir_case_safe(
        ws_path: &Path,
        from: &Path,
        to: &Path,
        label: &str,
    ) -> Result<(), VcsError> {
        // 仅在 Windows 大小写不敏感文件系统下需要两阶段临时目录中转
        let is_case_only = cfg!(windows)
            && from
                .file_name()
                .and_then(|n| n.to_str())
                .zip(to.file_name().and_then(|n| n.to_str()))
                .map(|(a, b)| a.eq_ignore_ascii_case(b))
                .unwrap_or(false);

        if !is_case_only {
            return fs::rename(from, to).map_err(|e| {
                VcsError::InvalidOperation(format!(
                    "策略目录重命名失败 ({:?} -> {:?})，目录或内部文件可能正被占用: {}",
                    from, to, e
                ))
            });
        }

        // 直接生成未占用的随机兄弟路径（避免 TempDir drop 删除空目录的预留竞态），遇 AlreadyExists 重试
        let mut last_err = None;
        let mut temp_dir = None;
        for _ in 0..8 {
            let mut rnd = [0u8; 8];
            getrandom::fill(&mut rnd)
                .map_err(|e| VcsError::IoError(format!("生成临时目录随机后缀失败: {}", e)))?;
            let hex: String = rnd.iter().map(|b| format!("{:02x}", b)).collect();
            let candidate = ws_path.join(format!(".tmp_{}_{}", label, hex));
            match fs::rename(from, &candidate) {
                Ok(()) => {
                    temp_dir = Some(candidate);
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    last_err = Some(e);
                }
                Err(e) => {
                    return Err(VcsError::InvalidOperation(format!(
                        "策略目录重命名失败 ({:?} -> {:?})，目录或内部文件可能正被占用: {}",
                        from, to, e
                    )));
                }
            }
        }
        let temp_dir = temp_dir.ok_or_else(|| {
            VcsError::InvalidOperation(format!(
                "策略目录重命名失败 ({:?} -> {:?})，无法分配空闲临时路径: {}",
                from,
                to,
                last_err
                    .map(|e| e.to_string())
                    .unwrap_or_else(|| "已达重试上限".to_string())
            ))
        })?;
        if let Err(e) = fs::rename(&temp_dir, to) {
            return match fs::rename(&temp_dir, from) {
                Ok(()) => Err(VcsError::InvalidOperation(format!(
                    "策略目录重命名失败: {}",
                    e
                ))),
                Err(rb_err) => {
                    tracing::error!(
                        "目录重命名回滚失败 ({:?} -> {:?}): {}",
                        temp_dir, from, rb_err
                    );
                    Err(VcsError::IoError(format!(
                        "策略目录重命名失败 ({}) 且自动恢复失败，当前物理目录位于 {:?}: {}",
                        e, temp_dir, rb_err
                    )))
                }
            };
        }
        Ok(())
    }

    /// 更新策略版本元数据（锁内解析引用，含物理目录原子重命名与 Windows 大小写重命名支持）
    pub fn update_version_meta(
        ws_path: &Path,
        index_manager: &IndexManager,
        target_ref: &str,
        args: UpdateVersionArgs,
    ) -> Result<VersionDetail, VcsError> {
        index_manager.with_workspace_lock(ws_path, || {
            let mut index = index_manager.read_index(ws_path)?;
            let version_id = IndexManager::resolve_ref(&index, target_ref)?;

            let (old_name, old_dir) = {
                let meta = index
                    .versions
                    .get(&version_id)
                    .ok_or_else(|| VcsError::VersionNotFound(version_id.clone()))?;
                (
                    IndexManager::version_dir_name(&version_id, meta).to_string(),
                    IndexManager::resolve_version_dir(ws_path, &version_id, meta)?,
                )
            };

            if lock_manager::is_locked(&old_dir) {
                return Err(VcsError::VersionLocked(version_id.clone()));
            }

            // 跟踪物理重命名状态以便写索引失败时逆向回滚
            let mut renamed_from_to: Option<(std::path::PathBuf, std::path::PathBuf)> = None;
            let mut updated_name: Option<String> = None;

            if let Some(new_name_raw) = args.name {
                let new_name = new_name_raw.trim().to_string();
                if new_name.is_empty() {
                    return Err(VcsError::InvalidOperation(
                        "版本目录名不能为空".to_string(),
                    ));
                }
                if new_name == old_name {
                        updated_name = Some(new_name);
                    } else {
                        file_ops::validate_version_name(&new_name)?;
                        IndexManager::ensure_version_name_unique(
                            &index,
                            &new_name,
                            Some(&version_id),
                        )?;
                        let new_dir = file_ops::resolve_safe_child(ws_path, &new_name)?;
                        // 仅在 Windows 大小写不敏感文件系统下允许纯大小写重命名跳过存在性检查，防止 POSIX 覆盖既有空目录
                        let is_case_only = cfg!(windows) && old_name.eq_ignore_ascii_case(&new_name);

                        if !is_case_only && new_dir.exists() {
                            return Err(VcsError::VersionAlreadyExists(format!(
                                "工作区中已存在同名目录 '{}'，无法重命名",
                                new_name
                            )));
                        }

                        if old_dir.is_dir() {
                            Self::rename_dir_case_safe(ws_path, &old_dir, &new_dir, "rename")?;
                            renamed_from_to = Some((old_dir, new_dir));
                        }
                        updated_name = Some(new_name);
                    }
                }

            let meta = index
                .versions
                .get_mut(&version_id)
                .ok_or_else(|| VcsError::VersionNotFound(version_id.clone()))?;
            if let Some(n) = updated_name {
                meta.name = n;
            }
            if let Some(t) = args.title {
                meta.title = t;
            }
            if let Some(s) = args.summary {
                meta.summary = s;
            }

            if let Err(e) = index_manager.write_index_atomic(ws_path, &index) {
                if let Some((orig, curr)) = renamed_from_to {
                    if let Err(rb_err) = Self::rename_dir_case_safe(ws_path, &curr, &orig, "rollback") {
                        tracing::error!(
                            "写索引失败且回滚目录重命名失败 ({:?} -> {:?}): {}",
                            curr, orig, rb_err
                        );
                        return Err(VcsError::IoError(format!(
                            "更新索引失败 ({}) 且目录回滚失败: {}",
                            e, rb_err
                        )));
                    }
                }
                return Err(e);
            }

            index_manager.get_version_detail(ws_path, &index, &version_id)
        })
    }

    /// 安全删除策略版本（锁内解析引用、锁定检查、移入回收站、祖父血统桥接，失败完整回滚）
    pub fn delete_version(
        ws_path: &Path,
        index_manager: &IndexManager,
        target_ref: &str,
    ) -> Result<String, VcsError> {
        index_manager.with_workspace_lock(ws_path, || {
            let mut index = index_manager.read_index(ws_path)?;
            let version_id = IndexManager::resolve_ref(&index, target_ref)?;

            let meta = index
                .versions
                .get(&version_id)
                .cloned()
                .ok_or_else(|| VcsError::VersionNotFound(version_id.clone()))?;

            let strategy_dir = IndexManager::resolve_version_dir(ws_path, &version_id, &meta)?;
            if lock_manager::is_locked(&strategy_dir) {
                return Err(VcsError::VersionLocked(format!(
                    "策略版本 '{}' 已被物理锁定，严禁删除。请先解锁再执行删除",
                    version_id
                )));
            }

            // 1. 物理移入回收站（支持失败回滚与后续恢复）
            TrashManager::move_to_trash(ws_path, &version_id, &meta)?;

            // 2. 依赖自动清洗与祖父血统平滑桥接
            DagEngine::prune_version(&mut index, &version_id);

            if let Err(e) = index_manager.write_index_atomic(ws_path, &index) {
                if let Err(rb_err) = TrashManager::rollback_move_to_trash(ws_path, &version_id, &meta) {
                    tracing::error!("删除版本写索引失败且回滚回收站失败 ({}): {}", version_id, rb_err);
                    return Err(VcsError::IoError(format!(
                        "更新索引失败 ({}) 且回收站回滚失败: {}",
                        e, rb_err
                    )));
                }
                return Err(e);
            }

            Ok(version_id)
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
                if let Err(rb_err) = TrashManager::rollback_restore(ws_path, version_id, &meta) {
                    tracing::error!("还原版本写索引失败且回滚目录失败 ({}): {}", version_id, rb_err);
                    return Err(VcsError::IoError(format!(
                        "更新索引失败 ({}) 且还原目录回滚失败: {}",
                        e, rb_err
                    )));
                }
                return Err(e);
            }
            TrashManager::finalize_restore(ws_path, version_id);
            Ok(meta)
        })
    }

    /// 激活指定版本为当前活动 HEAD（锁内解析引用；禁止切到已删除的孤儿分支）
    pub fn activate_version(
        ws_path: &Path,
        index_manager: &IndexManager,
        target_ref: &str,
    ) -> Result<String, VcsError> {
        index_manager.mutate_index(ws_path, |index| {
            let version_id = IndexManager::resolve_ref(index, target_ref)?;
            IndexManager::set_active_version_in_index(index, &version_id)?;
            Ok(version_id)
        })
    }
}
