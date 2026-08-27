use std::fs;
use std::path::Path;
use walkdir::WalkDir;

use crate::errors::VcsError;

/// 物理即真相 (Physical SSOT)：判断策略目录是否存在 .lock 空文件
pub fn is_locked(strategy_dir: &Path) -> bool {
    strategy_dir.join(".lock").exists()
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
    if !lock_file.exists() {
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
    if lock_file.exists() {
        fs::remove_file(lock_file)?;
    }
    Ok(())
}

/// 设置页全局清除所有锁定：批量遍历工作区各策略目录下所有 .lock 文件并删除
pub fn clear_all_locks(workspace_root: &Path) -> Result<usize, VcsError> {
    if !workspace_root.exists() {
        return Ok(0);
    }

    let mut cleared_count = 0;
    for entry in WalkDir::new(workspace_root)
        .max_depth(3)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !name.starts_with(".trash") && !name.starts_with(".backup") && !name.starts_with(".git")
        })
        .filter_map(|e| e.ok())
    {
        if entry.file_name() == ".lock" && entry.file_type().is_file() {
            if fs::remove_file(entry.path()).is_ok() {
                cleared_count += 1;
            }
        }
    }

    Ok(cleared_count)
}
