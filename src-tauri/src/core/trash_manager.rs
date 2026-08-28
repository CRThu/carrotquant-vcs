use std::fs;
use std::path::Path;

use crate::errors::VcsError;
use crate::models::{TrashItem, VersionMeta, WorkspaceIndex};

/// 安全回收站管理器 (.trash/)
pub struct TrashManager;

impl TrashManager {
    /// 将策略版本物理移入回收站
    pub fn move_to_trash(
        workspace_root: &Path,
        version_id: &str,
        meta: &VersionMeta,
    ) -> Result<(), VcsError> {
        let dir_name = if meta.name.is_empty() {
            version_id
        } else {
            &meta.name
        };
        let src_dir = workspace_root.join(dir_name);
        if !src_dir.is_dir() {
            return Err(VcsError::VersionNotFound(format!(
                "策略目录不存在: {:?}",
                src_dir
            )));
        }

        let trash_root = workspace_root.join(".trash");
        fs::create_dir_all(&trash_root)?;

        let dst_dir = trash_root.join(version_id);
        if dst_dir.exists() {
            let _ = fs::remove_dir_all(&dst_dir);
        }

        // 尝试原子 rename，若跨卷则 fallback 拷贝后删除
        if let Err(_) = fs::rename(&src_dir, &dst_dir) {
            super::file_ops::clone_version_dir(&src_dir, &dst_dir, &[])?;
            fs::remove_dir_all(&src_dir)?;
        }

        // 保存元数据 sidecar
        let trash_item = TrashItem {
            version_id: version_id.to_string(),
            deleted_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            original_meta: Some(meta.clone()),
        };

        let meta_path = trash_root.join(format!("{}.meta.json", version_id));
        let json_str = serde_json::to_string_pretty(&trash_item)?;
        fs::write(meta_path, json_str)?;

        Ok(())
    }

    /// 获取回收站中的所有暂存项列表
    pub fn list_trash(workspace_root: &Path) -> Result<Vec<TrashItem>, VcsError> {
        let trash_root = workspace_root.join(".trash");
        if !trash_root.is_dir() {
            return Ok(Vec::new());
        }

        let mut items = Vec::new();
        for entry in fs::read_dir(&trash_root)?.filter_map(|e| e.ok()) {
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                let ver_id = entry.file_name().to_string_lossy().to_string();
                let meta_path = trash_root.join(format!("{}.meta.json", ver_id));

                if meta_path.is_file() {
                    if let Ok(content) = fs::read_to_string(&meta_path) {
                        if let Ok(item) = serde_json::from_str::<TrashItem>(&content) {
                            items.push(item);
                            continue;
                        }
                    }
                }

                // 兜底项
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

    /// 从回收站还原指定版本
    pub fn restore_from_trash(
        workspace_root: &Path,
        version_id: &str,
        index: &mut WorkspaceIndex,
    ) -> Result<VersionMeta, VcsError> {
        let trash_root = workspace_root.join(".trash");
        let trash_dir = trash_root.join(version_id);

        if !trash_dir.is_dir() {
            return Err(VcsError::TrashItemNotFound(format!(
                "回收站中不存在版本: {}",
                version_id
            )));
        }

        // 读取 sidecar 恢复元数据
        let meta_path = trash_root.join(format!("{}.meta.json", version_id));
        let restored_meta = if meta_path.is_file() {
            let content = fs::read_to_string(&meta_path).unwrap_or_default();
            let _ = fs::remove_file(&meta_path);
            if let Ok(item) = serde_json::from_str::<TrashItem>(&content) {
                item.original_meta
            } else {
                None
            }
        } else {
            None
        };

        let meta = restored_meta.unwrap_or_else(|| VersionMeta {
            name: version_id.to_string(),
            parents: Vec::new(),
            branch: "main".to_string(),
            title: version_id.to_string(),
            created_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            summary: "从回收站还原".to_string(),
        });

        let target_dir_name = if meta.name.is_empty() {
            version_id
        } else {
            &meta.name
        };
        let target_dir = workspace_root.join(target_dir_name);
        if target_dir.exists() {
            return Err(VcsError::VersionAlreadyExists(format!(
                "工作区中已存在同名版本目录: {}",
                target_dir_name
            )));
        }

        fs::create_dir_all(workspace_root)?;

        // 移回物理目录
        if let Err(_) = fs::rename(&trash_dir, &target_dir) {
            super::file_ops::clone_version_dir(&trash_dir, &target_dir, &[])?;
            let _ = fs::remove_dir_all(&trash_dir);
        }

        index.versions.insert(version_id.to_string(), meta.clone());

        // 若当前工作区无激活版本，自动设为该版本
        if index.active_version.is_none() {
            index.active_version = Some(version_id.to_string());
        }

        Ok(meta)
    }

    /// 彻底清空回收站
    pub fn purge_trash(workspace_root: &Path) -> Result<(), VcsError> {
        let trash_root = workspace_root.join(".trash");
        if trash_root.is_dir() {
            fs::remove_dir_all(&trash_root)?;
            fs::create_dir_all(&trash_root)?;
        }
        Ok(())
    }
}
