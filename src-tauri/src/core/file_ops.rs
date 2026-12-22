use regex::Regex;
use std::fs;
use std::path::{Component, Path, PathBuf};
use walkdir::WalkDir;

use crate::errors::VcsError;

/// 内置默认忽略规则列表（缓存、系统隐藏文件、临时交换文件）
pub const DEFAULT_IGNORES: &[&str] = &[
    "__pycache__",
    "*.pyc",
    "*.pyo",
    "*.pyd",
    ".pytest_cache",
    ".DS_Store",
    "Thumbs.db",
    ".tmp*",
    "*.tmp",
    "*.tmp*",
    "*.swp",
    "*.swo",
    "*.bak",
    ".lock", // 物理克隆派生时，新版本默认处于未锁定可编辑状态
];

/// 校验版本后缀别名是否符合正则 ^[a-zA-Z0-9_-]+$
pub fn validate_version_name(name: &str) -> Result<(), VcsError> {
    if name.is_empty() {
        return Err(VcsError::InvalidVersionName("版本名称不能为空".to_string()));
    }
    let re = Regex::new(r"^[a-zA-Z0-9_-]+$").unwrap();
    if !re.is_match(name) {
        return Err(VcsError::InvalidVersionName(format!(
            "版本名称 '{}' 包含非法字符，仅允许英文、数字、下划线(_)与短横线(-)",
            name
        )));
    }
    Ok(())
}

/// 校验相对路径，防御路径穿越攻击（如 ../../ 等）
pub fn sanitize_relative_path(path: &str) -> Result<PathBuf, VcsError> {
    let raw_path = Path::new(path);
    let mut clean_buf = PathBuf::new();

    for comp in raw_path.components() {
        match comp {
            Component::Normal(p) => clean_buf.push(p),
            Component::CurDir => continue,
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(VcsError::PathTraversal(format!(
                    "检测到非法路径穿越尝试: '{}'",
                    path
                )));
            }
        }
    }

    if clean_buf.as_os_str().is_empty() {
        return Err(VcsError::PathTraversal("路径解析为空".to_string()));
    }

    Ok(clean_buf)
}

/// 读取工作区根目录的 .vcsignore（若存在），并与内置忽略规则合并
pub fn load_vcsignore(workspace_root: &Path) -> Vec<String> {
    let mut rules: Vec<String> = DEFAULT_IGNORES.iter().map(|s| s.to_string()).collect();
    let ignore_file = workspace_root.join(".vcsignore");
    if ignore_file.is_file() {
        if let Ok(content) = fs::read_to_string(&ignore_file) {
            for line in content.lines() {
                let trimmed = line.trim();
                if !trimmed.is_empty() && !trimmed.starts_with('#') {
                    rules.push(trimmed.to_string());
                }
            }
        }
    }
    rules
}

/// 判断给定的相对路径或文件名是否命中忽略规则
pub fn is_ignored(rel_path: &Path, ignore_rules: &[String]) -> bool {
    let path_str = rel_path.to_string_lossy().replace('\\', "/");
    let file_name = rel_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();

    for rule in ignore_rules {
        let rule_clean = rule.trim_matches('/');
        // 规则匹配目录名/文件名
        if file_name == *rule || path_str.contains(&format!("/{}/", rule_clean)) || path_str.starts_with(&format!("{}/", rule_clean)) || path_str == *rule_clean {
            return true;
        }
        // 通配符匹配 (*.pyc, *.tmp, .tmp*)
        if rule.starts_with("*.") {
            let ext = &rule[1..];
            if file_name.ends_with(ext) {
                return true;
            }
        } else if rule.starts_with('*') {
            let suffix = &rule[1..];
            if file_name.ends_with(suffix) {
                return true;
            }
        } else if rule.ends_with('*') {
            let prefix = &rule[..rule.len() - 1];
            if file_name.starts_with(prefix) {
                return true;
            }
        }
    }
    false
}

/// 创建空版本目录（不预置任何框架特定模板文件）
pub fn create_empty_version_dir(version_dir: &Path) -> Result<(), VcsError> {
    fs::create_dir_all(version_dir)?;
    Ok(())
}

/// 原子递归克隆策略目录（过滤忽略文件，并在临时文件夹就绪后原子重命名）
pub fn clone_version_dir(
    src_dir: &Path,
    dst_dir: &Path,
    ignore_rules: &[String],
) -> Result<(), VcsError> {
    if !src_dir.is_dir() {
        return Err(VcsError::VersionNotFound(format!(
            "克隆源策略目录不存在: {:?}",
            src_dir
        )));
    }
    if dst_dir.exists() {
        return Err(VcsError::VersionAlreadyExists(format!(
            "目标策略目录已存在: {:?}",
            dst_dir
        )));
    }

    let parent_dir = dst_dir.parent().ok_or_else(|| {
        VcsError::IoError("无法获取目标父目录".to_string())
    })?;

    // 创建具有唯一标识的临时目录
    let temp_name = format!(".tmp_clone_{}_{}", std::process::id(), chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0));
    let temp_dir = parent_dir.join(temp_name);
    fs::create_dir_all(&temp_dir)?;

    // 递归拷贝并过滤
    let copy_result = (|| -> Result<(), VcsError> {
        for entry in WalkDir::new(src_dir).into_iter().filter_map(|e| e.ok()) {
            let entry_path = entry.path();
            let rel_path = entry_path.strip_prefix(src_dir).map_err(|e| VcsError::IoError(e.to_string()))?;

            if rel_path.as_os_str().is_empty() {
                continue;
            }

            // 忽略文件过滤
            if is_ignored(rel_path, ignore_rules) {
                continue;
            }

            let target_sub_path = temp_dir.join(rel_path);

            if entry.file_type().is_dir() {
                fs::create_dir_all(&target_sub_path)?;
            } else if entry.file_type().is_file() {
                if let Some(p) = target_sub_path.parent() {
                    fs::create_dir_all(p)?;
                }
                fs::copy(entry_path, &target_sub_path)?;
            }
        }
        Ok(())
    })();

    if let Err(e) = copy_result {
        let _ = fs::remove_dir_all(&temp_dir);
        return Err(e);
    }

    // 原子重命名
    if let Err(e) = fs::rename(&temp_dir, dst_dir) {
        let _ = fs::remove_dir_all(&temp_dir);
        return Err(VcsError::IoError(format!("原子重命名目录失败: {}", e)));
    }

    Ok(())
}
