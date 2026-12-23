use std::fs;
use std::path::Path;

use crate::core::index_manager::IndexManager;
use crate::errors::VcsError;
use crate::models::WorkspaceIndex;

/// 物理即真相 (Physical SSOT)：判断策略目录是否存在 .lock 普通文件
pub fn is_locked(strategy_dir: &Path) -> bool {
    strategy_dir.join(".lock").is_file()
}

/// 锁定指定策略版本（在该目录下创建 .lock 空文件）
pub fn lock_version(strategy_dir: &Path) -> Result<(), VcsError> {
    if !strategy_dir.is_dir() {
        return Err(VcsError::VersionNotFound(format!(
            "策略目录不存在: {:?}",
            strategy_dir
        )));
    }
    let lock_file = strategy_dir.join(".lock");
    if !lock_file.is_file() {
        fs::write(lock_file, "")?;
    }
    Ok(())
}

/// 解锁指定策略版本（删除该目录下的 .lock 空文件）
pub fn unlock_version(strategy_dir: &Path) -> Result<(), VcsError> {
    if !strategy_dir.is_dir() {
        return Err(VcsError::VersionNotFound(format!(
            "策略目录不存在: {:?}",
            strategy_dir
        )));
    }
    let lock_file = strategy_dir.join(".lock");
    if lock_file.is_file() {
        fs::remove_file(lock_file)?;
    }
    Ok(())
}

/// 设置页全局清除所有锁定：仅按 cqvcs.yaml 注册的版本目录白名单清除直属 .lock 文件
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
        if lock_file.is_file() {
            fs::remove_file(lock_file)?;
            cleared_count += 1;
        }
    }

    Ok(cleared_count)
}
