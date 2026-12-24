use axum::{extract::Query, Json};
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

use crate::core::file_ops;
use crate::errors::VcsError;
use crate::models::{BrowseDirsResponse, DirEntryItem};

#[derive(Deserialize)]
pub struct BrowseDirsQuery {
    pub path: Option<String>,
}

/// 宿主本地目录浏览端点（供桌面/Web 工作区选择器使用，独立于 VCS 领域内核）
pub async fn browse_directories_endpoint(
    Query(query): Query<BrowseDirsQuery>,
) -> Result<Json<BrowseDirsResponse>, VcsError> {
    let drives = get_system_drives();

    let target_path = match query.path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => {
            // 将裸 Windows 盘符（如 "D:"）归一化为 "D:\"，避免解析为该盘当前工作目录
            let normalized = if cfg!(windows)
                && p.len() == 2
                && p.as_bytes()[0].is_ascii_alphabetic()
                && p.as_bytes()[1] == b':'
            {
                format!("{}\\", p)
            } else {
                p.to_string()
            };
            let pb = PathBuf::from(&normalized);
            if !pb.is_dir() {
                return Err(VcsError::FileNotFound(format!("目录不存在: {}", p)));
            }
            pb
        }
        None => {
            if let Some(first_drive) = drives.first() {
                if first_drive.ends_with('/') {
                    PathBuf::from(first_drive)
                } else {
                    PathBuf::from(format!("{}\\", first_drive))
                }
            } else {
                dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
            }
        }
    };

    let current_str = file_ops::normalize_abs_path(&target_path);
    let canonical_current = target_path
        .canonicalize()
        .unwrap_or_else(|_| target_path.clone());
    let parent_path = canonical_current.parent().map(file_ops::normalize_path_str);

    let dir_entries = fs::read_dir(&canonical_current)
        .map_err(|e| VcsError::IoError(format!("无法读取目录 '{}': {}", current_str, e)))?;

    let mut entries = Vec::new();
    for entry in dir_entries.filter_map(|e| e.ok()) {
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        if is_dir {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('$') || name == "System Volume Information" {
                continue;
            }
            entries.push(DirEntryItem {
                name,
                path: file_ops::normalize_path_str(&entry.path()),
                is_dir: true,
            });
        }
    }

    entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    Ok(Json(BrowseDirsResponse {
        current_path: current_str,
        parent_path,
        drives,
        entries,
    }))
}

fn get_system_drives() -> Vec<String> {
    #[cfg(windows)]
    {
        let mut drives = Vec::new();
        for c in b'A'..=b'Z' {
            let drive = format!("{}:\\", c as char);
            if Path::new(&drive).exists() {
                drives.push(format!("{}:", c as char));
            }
        }
        drives
    }
    #[cfg(not(windows))]
    {
        vec!["/".to_string()]
    }
}
