use std::fs;
use std::path::{Path, PathBuf};

use crate::errors::VcsError;
use crate::models::{TrashItem, VersionMeta, WorkspaceIndex};
use super::{branch_service::BranchService, dag_engine::DagEngine, file_ops, index_manager::IndexManager};

/// 安全回收站管理器 (.trash/)
pub struct TrashManager;

impl TrashManager {
    /// 校验并返回安全的 .trash 根目录（全方法统一拦截符号链接与 Windows Junction）
    fn safe_trash_root(workspace_root: &Path) -> Result<PathBuf, VcsError> {
        let trash_root = workspace_root.join(".trash");
        file_ops::reject_symlink_or_reparse(&trash_root, ".trash")?;
        Ok(trash_root)
    }

    fn trash_meta_path(trash_root: &Path, version_id: &str) -> PathBuf {
        trash_root.join(format!("{}.meta.json", version_id))
    }

    /// 将版本物理移入回收站（不覆写既有同名暂存项）
    pub fn move_to_trash(
        workspace_root: &Path,
        version_id: &str,
        meta: &VersionMeta,
    ) -> Result<(), VcsError> {
        file_ops::validate_safe_id(version_id)?;
        let src_dir = IndexManager::resolve_version_dir(workspace_root, version_id, meta)?;
        if !src_dir.is_dir() {
            return Err(VcsError::VersionNotFound(format!(
                "版本目录不存在: {:?}",
                src_dir
            )));
        }

        let trash_root = Self::safe_trash_root(workspace_root)?;
        fs::create_dir_all(&trash_root)?;

        let dst_dir = file_ops::resolve_safe_child(&trash_root, version_id)?;
        if dst_dir.exists() {
            return Err(VcsError::VersionAlreadyExists(format!(
                "回收站中已存在版本 '{}'，请先还原或清空后再删除",
                version_id
            )));
        }

        // 原子移动至回收站（直接原子 rename）
        file_ops::move_dir_atomic(&src_dir, &dst_dir)?;

        // 原子保存元数据 sidecar（写入失败则逆向移回源目录并显式报告回滚结果）
        let trash_item = TrashItem {
            version_id: version_id.to_string(),
            deleted_at: file_ops::format_now(),
            original_meta: Some(meta.clone()),
        };

        let meta_path = Self::trash_meta_path(&trash_root, version_id);
        let json_str = serde_json::to_string_pretty(&trash_item)?;
        if let Err(e) = file_ops::write_file_atomic(&meta_path, &json_str) {
            if let Err(rb_err) = file_ops::move_dir_atomic(&dst_dir, &src_dir) {
                tracing::error!(
                    "写入回收站元数据失败且回滚移回源目录失败 ({:?} -> {:?}): {}",
                    dst_dir, src_dir, rb_err
                );
                return Err(VcsError::IoError(format!(
                    "写入回收站元数据失败 ({}) 且回滚移回失败（目录仍位于 {:?}）: {}",
                    e, dst_dir, rb_err
                )));
            }
            return Err(VcsError::IoError(format!("写入回收站元数据失败: {}", e)));
        }

        Ok(())
    }

    /// 回滚移入回收站操作（用于 delete_version 写索引失败时恢复现场）
    pub fn rollback_move_to_trash(
        workspace_root: &Path,
        version_id: &str,
        meta: &VersionMeta,
    ) -> Result<(), VcsError> {
        file_ops::validate_safe_id(version_id)?;
        let trash_root = Self::safe_trash_root(workspace_root)?;
        let trash_dir = file_ops::resolve_safe_child(&trash_root, version_id)?;
        let src_dir = IndexManager::resolve_version_dir(workspace_root, version_id, meta)?;
        if trash_dir.is_dir() && !src_dir.exists() {
            file_ops::move_dir_atomic(&trash_dir, &src_dir)?;
        }
        let meta_path = Self::trash_meta_path(&trash_root, version_id);
        if meta_path.is_file() {
            if let Err(e) = fs::remove_file(&meta_path) {
                tracing::warn!("清理回收站元数据失败 {:?}: {}", meta_path, e);
            }
        }
        Ok(())
    }

    /// 获取回收站中的所有暂存项列表
    pub fn list_trash(workspace_root: &Path) -> Result<Vec<TrashItem>, VcsError> {
        let trash_root = Self::safe_trash_root(workspace_root)?;
        if !trash_root.is_dir() {
            return Ok(Vec::new());
        }

        let mut items = Vec::new();
        for entry in fs::read_dir(&trash_root)? {
            let entry = entry?;
            match file_ops::is_symlink_or_reparse(&entry.path()) {
                Ok(true) => continue,
                Err(e) => {
                    tracing::warn!("跳过无法读取属性的回收站条目 {:?}: {}", entry.path(), e);
                    continue;
                }
                Ok(false) => {}
            }
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                let ver_id = entry.file_name().to_string_lossy().to_string();
                let meta_path = Self::trash_meta_path(&trash_root, &ver_id);

                match file_ops::is_symlink_or_reparse(&meta_path) {
                    Ok(true) => {
                        tracing::warn!("跳过符号链接或联接的回收站元数据 {:?}", meta_path);
                    }
                    Err(e) => {
                        tracing::warn!("无法读取回收站元数据属性 {:?}: {}", meta_path, e);
                    }
                    Ok(false) => {
                        if meta_path.is_file() {
                            match fs::read_to_string(&meta_path) {
                                Ok(content) => match serde_json::from_str::<TrashItem>(&content) {
                                    Ok(item) => {
                                        items.push(item);
                                        continue;
                                    }
                                    Err(e) => {
                                        tracing::warn!("解析回收站元数据失败 {:?}: {}", meta_path, e);
                                    }
                                },
                                Err(e) => {
                                    tracing::warn!("读取回收站元数据失败 {:?}: {}", meta_path, e);
                                }
                            }
                        }
                    }
                }

                items.push(TrashItem {
                    version_id: ver_id,
                    deleted_at: "未知时间".to_string(),
                    original_meta: None,
                });
            }
        }

        items.sort_by(|a, b| b.deleted_at.cmp(&a.deleted_at));
        Ok(items)
    }

    /// 从回收站还原指定版本（在目录移回与索引持久化全部完成前保留 .meta.json）
    pub fn restore_from_trash(
        workspace_root: &Path,
        version_id: &str,
        index: &mut WorkspaceIndex,
    ) -> Result<VersionMeta, VcsError> {
        file_ops::validate_safe_id(version_id)?;
        if version_id.eq_ignore_ascii_case("HEAD") {
            return Err(VcsError::InvalidVersionName(
                "禁止从回收站还原保留引用名 'HEAD'".to_string(),
            ));
        }

        let trash_root = Self::safe_trash_root(workspace_root)?;
        let trash_dir = file_ops::resolve_safe_child(&trash_root, version_id)?;

        if !trash_dir.is_dir() {
            return Err(VcsError::TrashItemNotFound(format!(
                "回收站中不存在版本: {}",
                version_id
            )));
        }
        if index.versions.contains_key(version_id) {
            return Err(VcsError::VersionAlreadyExists(format!(
                "索引中已存在版本: {}",
                version_id
            )));
        }

        // 读取 sidecar 元数据，暂不删除（仅在 finalize_restore 中提交成功后清理）
        let meta_path = Self::trash_meta_path(&trash_root, version_id);
        file_ops::reject_symlink_or_reparse(&meta_path, &format!(".trash/{}.meta.json", version_id))?;
        let restored_meta = if meta_path.is_file() {
            let content = fs::read_to_string(&meta_path)?;
            let item: TrashItem = serde_json::from_str(&content)
                .map_err(|e| VcsError::JsonError(format!("解析回收站元数据失败: {}", e)))?;
            item.original_meta
        } else {
            None
        };

        let has_sidecar = restored_meta.is_some();
        let mut meta = match restored_meta {
            Some(m) => m,
            None => {
                if !index.branches.contains_key(&index.active_branch) {
                    return Err(VcsError::InvalidOperation(
                        "回收站元数据缺失且当前无有效目标分支，无法自动还原".to_string(),
                    ));
                }
                tracing::warn!(
                    "回收站版本 '{}' 缺少有效 original_meta，将按当前活跃分支 '{}' 构建兜底元数据",
                    version_id,
                    index.active_branch
                );
                VersionMeta {
                    dir: version_id.to_string(),
                    parents: Vec::new(),
                    branch: index.active_branch.clone(),
                    title: version_id.to_string(),
                    created_at: file_ops::format_now(),
                    summary: "从回收站还原".to_string(),
                }
            }
        };
        // 清洗已不存在的悬空父引用并保序去重（保留自引用以便下方 detect_cycle 显式拦截损坏环路元数据）
        let mut seen_parents = std::collections::HashSet::new();
        meta.parents.retain(|p| {
            (p == version_id || index.versions.contains_key(p)) && seen_parents.insert(p.clone())
        });

        let target_dir_name = IndexManager::version_dir_name(version_id, &meta);
        if has_sidecar && target_dir_name != version_id {
            file_ops::validate_version_dir(target_dir_name)?;
        } else {
            file_ops::validate_safe_id(target_dir_name)?;
        }
        IndexManager::ensure_version_name_unique(index, target_dir_name, Some(version_id))?;
        BranchService::validate_branch_name(&meta.branch)?;
        let target_dir = file_ops::resolve_safe_child(workspace_root, target_dir_name)?;

        if target_dir.exists() {
            return Err(VcsError::VersionAlreadyExists(format!(
                "工作区中已存在同名版本目录: {}",
                target_dir_name
            )));
        }

        // 前置环路检测：在移动任何物理目录或修改真实索引前校验，保证失败零脏状态
        let mut simulated_versions = index.versions.clone();
        simulated_versions.insert(version_id.to_string(), meta.clone());
        DagEngine::detect_cycle(&simulated_versions)?;

        fs::create_dir_all(workspace_root)?;

        // 在暂存副本上先完成索引状态更新，避免后续校验失败导致已移回目录与原索引失步
        let mut next_index = index.clone();
        next_index.versions.insert(version_id.to_string(), meta.clone());

        // 若目标分支不存在或为空指针则恢复分支指针
        if !meta.branch.is_empty()
            && next_index
                .branches
                .get(&meta.branch)
                .and_then(|s| s.as_deref())
                .is_none()
        {
            next_index
                .branches
                .insert(meta.branch.clone(), Some(version_id.to_string()));
        }

        // 移回物理目录；若活跃指针更新失败立即回滚目录移动
        file_ops::move_dir_atomic(&trash_dir, &target_dir)?;
        if next_index.active_version.is_none() {
            if let Err(e) = IndexManager::set_active_version_in_index(&mut next_index, version_id) {
                if let Err(rb_err) = file_ops::move_dir_atomic(&target_dir, &trash_dir) {
                    tracing::error!(
                        "回收站还原更新活跃指针失败且目录回滚失败 ({:?} -> {:?}): {}",
                        target_dir, trash_dir, rb_err
                    );
                }
                return Err(e);
            }
        }
        *index = next_index;

        Ok(meta)
    }

    /// 回收站还原索引落盘成功后清理 sidecar 元数据
    pub fn finalize_restore(workspace_root: &Path, version_id: &str) {
        let trash_root = match Self::safe_trash_root(workspace_root) {
            Ok(p) => p,
            Err(e) => {
                tracing::warn!("清理回收站元数据失败（无法解析 .trash）: {}", e);
                return;
            }
        };
        let meta_path = Self::trash_meta_path(&trash_root, version_id);
        if let Err(e) = fs::remove_file(&meta_path) {
            if e.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!("清理回收站元数据失败 {:?}: {}", meta_path, e);
            }
        }
    }

    /// 回滚回收站还原操作（用于写索引失败时把目录退回回收站）
    pub fn rollback_restore(
        workspace_root: &Path,
        version_id: &str,
        meta: &VersionMeta,
    ) -> Result<(), VcsError> {
        file_ops::validate_safe_id(version_id)?;
        let trash_root = Self::safe_trash_root(workspace_root)?;
        let target_dir = IndexManager::resolve_version_dir(workspace_root, version_id, meta)?;
        let trash_dir = file_ops::resolve_safe_child(&trash_root, version_id)?;
        if target_dir.is_dir() && !trash_dir.exists() {
            file_ops::move_dir_atomic(&target_dir, &trash_dir)?;
        }
        Ok(())
    }

    /// 彻底清空回收站（调用方须已持有工作区排他锁；防御 symlink 与 Windows Junction）
    pub fn purge_trash(workspace_root: &Path) -> Result<(), VcsError> {
        let trash_root = Self::safe_trash_root(workspace_root)?;
        if trash_root.is_dir() {
            fs::remove_dir_all(&trash_root)?;
            fs::create_dir_all(&trash_root)?;
        }
        Ok(())
    }
}
