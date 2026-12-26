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

/// 创建新版本的参数
#[derive(Debug, Clone)]
pub struct CreateVersionArgs {
    pub dir: String,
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
    pub dir: String,
    pub title: String,
    pub summary: String,
    pub parents: Vec<String>,
    pub branch: String,
    pub base_parent: Option<String>,
    pub expect_head: Option<String>,
}

/// 更新版本元数据或重命名目录的参数
#[derive(Debug, Clone)]
pub struct UpdateVersionArgs {
    pub dir: Option<String>,
    pub branch: Option<String>,
    pub title: Option<String>,
    pub summary: Option<String>,
}

/// create_version_locked 内部父节点解析策略（单点消除 bool 组合歧义）
#[derive(Debug, Clone, Copy)]
enum ParentMode {
    /// REST API：省略 parent 即根节点；is_empty 与 parent 正交
    ExplicitOrRoot,
    /// CLI fork：省略 parent 默认取 HEAD；无父节点时显式报错（禁止隐式建空目录）
    ForkFromActive,
    /// CLI new：始终建空目录；is_root 时置 []，否则省略 parent 默认取 HEAD
    NewEmpty { is_root: bool },
}

/// 版本生命周期核心服务（单一内核）
pub struct VersionService;

impl VersionService {
    /// DRY 内部核心：校验目录名与分支、创建/克隆目录、原子更新索引并失败回滚
    #[allow(clippy::too_many_arguments)]
    fn commit_new_version(
        ws_path: &Path,
        index_manager: &IndexManager,
        index: &mut WorkspaceIndex,
        raw_dir: &str,
        raw_title: &str,
        summary: String,
        raw_branch: &str,
        parents: Vec<String>,
        clone_source_dir: Option<&Path>,
    ) -> Result<VersionDetail, VcsError> {
        let next_id = index_manager.allocate_next_version_id(ws_path, index);
        let trimmed_dir = raw_dir.trim();
        let final_dir = if trimmed_dir.is_empty() {
            file_ops::generate_unique_version_name(ws_path, index)?
        } else {
            file_ops::validate_version_dir(trimmed_dir)?;
            trimmed_dir.to_string()
        };

        let target_branch = if raw_branch.trim().is_empty() {
            index.active_branch.clone()
        } else {
            raw_branch.trim().to_string()
        };
        BranchService::validate_branch_name(&target_branch)?;
        Self::verify_branch_head(index, &target_branch, &parents)?;

        IndexManager::ensure_version_name_unique(index, &final_dir, None)?;
        let target_dir = file_ops::resolve_safe_child(ws_path, &final_dir)?;
        if target_dir.exists() {
            return Err(VcsError::VersionAlreadyExists(format!(
                "目录 '{}' 已存在，请指定不同的目录名",
                final_dir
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
            dir: final_dir,
            parents,
            branch: target_branch.clone(),
            title: final_title,
            created_at: file_ops::format_now(),
            summary,
        };

        index.versions.insert(new_ver_id.clone(), meta);
        index
            .branches
            .insert(target_branch.clone(), Some(new_ver_id.clone()));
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
        if let Some(Some(branch_head)) = index.branches.get(target_branch) {
            if !Self::is_branch_head_reachable(index, branch_head, parents) {
                return Err(VcsError::InvalidOperation(format!(
                    "父版本未包含分支 '{}' 的最新节点 ('{}')，直接创建会回拨分支指针；请指定新分支 (-b/--branch) 或切回 '{}'",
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

    /// 锁内执行版本创建的核心实现（CLI fork / CLI new / REST create 共享单一内核）
    fn create_version_locked(
        ws_path: &Path,
        index_manager: &IndexManager,
        args: CreateVersionArgs,
        parent_mode: ParentMode,
    ) -> Result<VersionDetail, VcsError> {
        let mut index = index_manager.read_index(ws_path)?;
        Self::verify_expect_head(&index, args.expect_head.as_deref())?;

        let (parents, force_empty) = match parent_mode {
            ParentMode::ExplicitOrRoot => {
                let p = match &args.parent {
                    Some(p_ref) if !p_ref.trim().is_empty() => {
                        vec![IndexManager::resolve_ref(&index, p_ref)?]
                    }
                    _ => Vec::new(),
                };
                (p, args.is_empty)
            }
            ParentMode::ForkFromActive => {
                let p = match &args.parent {
                    Some(p_ref) if !p_ref.trim().is_empty() => {
                        vec![IndexManager::resolve_ref(&index, p_ref)?]
                    }
                    _ => index.active_version.clone().into_iter().collect(),
                };
                if p.is_empty() {
                    let msg = if index.versions.is_empty() {
                        "当前工作区为空，无法克隆派生；请先使用 'cqvcs new' 创建初始版本"
                    } else {
                        "当前分支无活跃版本，无法默认克隆；请指定 --from <REF> 或先使用 'cqvcs new'"
                    };
                    return Err(VcsError::InvalidOperation(msg.to_string()));
                }
                (p, false)
            }
            ParentMode::NewEmpty { is_root } => {
                if is_root && args.parent.as_deref().is_some_and(|s| !s.trim().is_empty()) {
                    return Err(VcsError::InvalidOperation(
                        "--root 与 --from 互斥，不能同时指定".to_string(),
                    ));
                }
                let p = if is_root {
                    Vec::new()
                } else {
                    match &args.parent {
                        Some(p_ref) if !p_ref.trim().is_empty() => {
                            vec![IndexManager::resolve_ref(&index, p_ref)?]
                        }
                        _ => index.active_version.clone().into_iter().collect(),
                    }
                };
                (p, true)
            }
        };

        let clone_src = if force_empty || parents.is_empty() {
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
            &args.dir,
            &args.title,
            args.summary,
            &args.branch,
            parents,
            clone_src.as_deref(),
        )
    }

    /// REST 通用创建入口（parent 与 is_empty 正交；省略 parent 创建根节点）
    pub fn create_version(
        ws_path: &Path,
        index_manager: &IndexManager,
        args: CreateVersionArgs,
    ) -> Result<VersionDetail, VcsError> {
        index_manager.with_workspace_lock(ws_path, || {
            Self::create_version_locked(ws_path, index_manager, args, ParentMode::ExplicitOrRoot)
        })
    }

    /// CLI fork 入口：始终克隆父目录（省略 parent 默认取 HEAD；工作区为空时显式报错）
    pub fn fork_version(
        ws_path: &Path,
        index_manager: &IndexManager,
        args: CreateVersionArgs,
    ) -> Result<VersionDetail, VcsError> {
        index_manager.with_workspace_lock(ws_path, || {
            Self::create_version_locked(ws_path, index_manager, args, ParentMode::ForkFromActive)
        })
    }

    /// CLI new 入口：始终创建空目录（is_root 为 true 时断开血统 parents: []，否则继承 HEAD 或 parent）
    pub fn create_empty_version(
        ws_path: &Path,
        index_manager: &IndexManager,
        args: CreateVersionArgs,
        is_root: bool,
    ) -> Result<VersionDetail, VcsError> {
        index_manager.with_workspace_lock(ws_path, || {
            Self::create_version_locked(
                ws_path,
                index_manager,
                args,
                ParentMode::NewEmpty { is_root },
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

            let base_id = match args.base_parent.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(raw_base) => IndexManager::resolve_ref(&index, raw_base)?,
                None => deduped_parents[0].clone(),
            };
            if !deduped_parents.contains(&base_id) {
                return Err(VcsError::InvalidOperation(format!(
                    "base 版本 '{}' 必须属于合并父版本 {:?} 之一",
                    base_id, deduped_parents
                )));
            }
            let base_meta = index
                .versions
                .get(&base_id)
                .ok_or_else(|| VcsError::VersionNotFound(base_id.clone()))?;
            let base_dir = IndexManager::resolve_version_dir(ws_path, &base_id, base_meta)?;
            if !base_dir.is_dir() {
                return Err(VcsError::VersionNotFound(format!(
                    "base 版本 '{}' 物理目录不存在: {:?}",
                    base_id, base_dir
                )));
            }

            Self::commit_new_version(
                ws_path,
                index_manager,
                &mut index,
                &args.dir,
                &args.title,
                args.summary,
                &args.branch,
                deduped_parents,
                Some(&base_dir),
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
                    "版本目录重命名失败 ({:?} -> {:?})，目录或内部文件可能正被占用: {}",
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
                        "版本目录重命名失败 ({:?} -> {:?})，目录或内部文件可能正被占用: {}",
                        from, to, e
                    )));
                }
            }
        }
        let temp_dir = temp_dir.ok_or_else(|| {
            VcsError::InvalidOperation(format!(
                "版本目录重命名失败 ({:?} -> {:?})，无法分配空闲临时路径: {}",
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
                    "版本目录重命名失败: {}",
                    e
                ))),
                Err(rb_err) => {
                    tracing::error!(
                        "目录重命名回滚失败 ({:?} -> {:?}): {}",
                        temp_dir, from, rb_err
                    );
                    Err(VcsError::IoError(format!(
                        "版本目录重命名失败 ({}) 且自动恢复失败，当前物理目录位于 {:?}: {}",
                        e, temp_dir, rb_err
                    )))
                }
            };
        }
        Ok(())
    }

    /// 更新版本元数据或原子重命名物理目录（锁内解析引用，支持 Windows 大小写重命名）
    pub fn update_version_meta(
        ws_path: &Path,
        index_manager: &IndexManager,
        target_ref: &str,
        args: UpdateVersionArgs,
    ) -> Result<VersionDetail, VcsError> {
        index_manager.with_workspace_lock(ws_path, || {
            let mut index = index_manager.read_index(ws_path)?;
            let version_id = IndexManager::resolve_ref(&index, target_ref)?;

            let (old_dir_name, old_dir, old_branch) = {
                let meta = index
                    .versions
                    .get(&version_id)
                    .ok_or_else(|| VcsError::VersionNotFound(version_id.clone()))?;
                (
                    IndexManager::version_dir_name(&version_id, meta).to_string(),
                    IndexManager::resolve_version_dir(ws_path, &version_id, meta)?,
                    meta.branch.clone(),
                )
            };

            if lock_manager::is_locked(&old_dir) {
                return Err(VcsError::VersionLocked(version_id.clone()));
            }

            // 在执行任何磁盘目录重命名前校验目标分支，避免半程失败
            let updated_branch = if let Some(raw_branch) = args.branch {
                let new_branch = raw_branch.trim().to_string();
                BranchService::validate_branch_name(&new_branch)?;
                if !index.branches.contains_key(&new_branch) {
                    return Err(VcsError::BranchNotFound(new_branch));
                }
                (new_branch != old_branch).then_some(new_branch)
            } else {
                None
            };

            // 跟踪物理重命名状态以便写索引失败时逆向回滚
            let mut renamed_from_to: Option<(std::path::PathBuf, std::path::PathBuf)> = None;
            let mut updated_dir: Option<String> = None;

            if let Some(new_dir_raw) = args.dir {
                let new_dir_name = new_dir_raw.trim().to_string();
                if new_dir_name.is_empty() {
                    return Err(VcsError::InvalidOperation(
                        "版本目录名不能为空".to_string(),
                    ));
                }
                if new_dir_name == old_dir_name {
                    updated_dir = Some(new_dir_name);
                } else {
                    file_ops::validate_version_dir(&new_dir_name)?;
                    IndexManager::ensure_version_name_unique(
                        &index,
                        &new_dir_name,
                        Some(&version_id),
                    )?;
                    let new_dir = file_ops::resolve_safe_child(ws_path, &new_dir_name)?;
                    // 仅在 Windows 大小写不敏感文件系统下允许纯大小写重命名跳过存在性检查，防止 POSIX 覆盖既有空目录
                    let is_case_only =
                        cfg!(windows) && old_dir_name.eq_ignore_ascii_case(&new_dir_name);

                    if !is_case_only && new_dir.exists() {
                        return Err(VcsError::VersionAlreadyExists(format!(
                            "工作区中已存在同名目录 '{}'，无法重命名",
                            new_dir_name
                        )));
                    }

                    if old_dir.is_dir() {
                        Self::rename_dir_case_safe(ws_path, &old_dir, &new_dir, "rename")?;
                        renamed_from_to = Some((old_dir, new_dir));
                    }
                    updated_dir = Some(new_dir_name);
                }
            }

            let meta = index
                .versions
                .get_mut(&version_id)
                .ok_or_else(|| VcsError::VersionNotFound(version_id.clone()))?;
            if let Some(d) = updated_dir {
                meta.dir = d;
            }
            if let Some(ref b) = updated_branch {
                meta.branch = b.clone();
            }
            if let Some(t) = args.title {
                meta.title = t;
            }
            if let Some(s) = args.summary {
                meta.summary = s;
            }

            if let Some(new_branch) = updated_branch {
                let ver_num = IndexManager::extract_version_number(&version_id).unwrap_or(0);

                // 旧分支头若指向该版本，回拨至旧分支剩余的最大 v{N}（无剩余则置空保留分支名）
                if index.branches.get(&old_branch).and_then(|v| v.as_deref())
                    == Some(version_id.as_str())
                {
                    let fallback = index
                        .versions
                        .iter()
                        .filter(|(_, m)| m.branch == old_branch)
                        .max_by_key(|(id, _)| IndexManager::extract_version_number(id).unwrap_or(0))
                        .map(|(id, _)| id.clone());
                    index.branches.insert(old_branch, fallback);
                }

                // 目标分支为空或头指针编号更小时推进，并在移动当前活跃版本时对齐 active_branch
                let should_advance =
                    match index.branches.get(&new_branch).and_then(|v| v.as_deref()) {
                        None => true,
                        Some(head_id) => {
                            IndexManager::extract_version_number(head_id).unwrap_or(0) < ver_num
                        }
                    };
                if should_advance {
                    index
                        .branches
                        .insert(new_branch.clone(), Some(version_id.clone()));
                }
                if index.active_version.as_deref() == Some(version_id.as_str()) {
                    index.active_branch = new_branch;
                }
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
                    "版本 '{}' 已被锁定（软锁），严禁删除。请先解锁再执行删除",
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
