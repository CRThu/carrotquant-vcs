use std::fs;
use std::path::Path;

use crate::core::file_ops;
use crate::core::index_manager::IndexManager;
use crate::errors::VcsError;
use crate::models::WorkspaceIndex;

/// 物理即真相 (Physical SSOT)：判断策略目录是否存在 .lock 文件（异常或符号链接按 fail-closed 视作锁定，防止误删误改）
pub fn is_locked(strategy_dir: &Path) -> bool {
    let lock_file = strategy_dir.join(".lock");
    match file_ops::is_symlink_or_reparse(&lock_file) {
        Ok(false) => lock_file.is_file(),
        Ok(true) | Err(_) => true,
    }
}

/// 锁定指定策略版本（在该目录下创建 .lock 空文件，拒绝跟随 symlink/Junction）
pub fn lock_version(strategy_dir: &Path) -> Result<(), VcsError> {
    if !strategy_dir.is_dir() {
        return Err(VcsError::VersionNotFound(format!(
            "策略目录不存在: {:?}",
            strategy_dir
        )));
    }
    let lock_file = strategy_dir.join(".lock");
    file_ops::reject_symlink_or_reparse(&lock_file, ".lock")?;
    if !lock_file.is_file() {
        fs::write(lock_file, "")?;
    }
    Ok(())
}

/// 解锁指定策略版本（删除该目录下的 .lock 空文件，拒绝跟随 symlink/Junction）
pub fn unlock_version(strategy_dir: &Path) -> Result<(), VcsError> {
    if !strategy_dir.is_dir() {
        return Err(VcsError::VersionNotFound(format!(
            "策略目录不存在: {:?}",
            strategy_dir
        )));
    }
    let lock_file = strategy_dir.join(".lock");
    file_ops::reject_symlink_or_reparse(&lock_file, ".lock")?;
    if lock_file.is_file() {
        fs::remove_file(lock_file)?;
    }
    Ok(())
}

/// 单点权威锁/解锁事务入口（供 CLI 与 REST 共享：排他锁内解析引用并操作 .lock）
pub fn set_lock_by_ref(
    ws_path: &Path,
    index_manager: &IndexManager,
    target_ref: &str,
    lock: bool,
) -> Result<String, VcsError> {
    index_manager.with_workspace_lock(ws_path, || {
        let index = index_manager.read_index(ws_path)?;
        let (ver_id, strategy_dir) = IndexManager::resolve_version_entry(ws_path, &index, target_ref)?;
        if lock {
            lock_version(&strategy_dir)?;
        } else {
            unlock_version(&strategy_dir)?;
        }
        Ok(ver_id)
    })
}

/// 设置页全局清除所有锁定：仅按 cqvcs.yaml 注册的版本目录白名单清除直属 .lock 普通文件
pub fn clear_all_locks(
    workspace_root: &Path,
    index: &WorkspaceIndex,
) -> Result<usize, VcsError> {
    if !workspace_root.is_dir() {
        return Ok(0);
    }

    let mut cleared_count = 0;
    for (ver_id, meta) in &index.versions {
        let ver_dir = IndexManager::resolve_version_dir(workspace_root, ver_id, meta)?;
        let lock_file = ver_dir.join(".lock");
        if matches!(file_ops::is_symlink_or_reparse(&lock_file), Ok(false)) && lock_file.is_file() {
            fs::remove_file(lock_file)?;
            cleared_count += 1;
        }
    }

    Ok(cleared_count)
}
