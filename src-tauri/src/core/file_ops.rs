use ignore::gitignore::{Gitignore, GitignoreBuilder};
use std::fs;
use std::path::{Component, Path, PathBuf};
use tempfile::TempDir;
use walkdir::{DirEntry, WalkDir};

use crate::errors::VcsError;

/// 默认写入新建工作区 .vcsignore 的初始模板（运行时严格以 .vcsignore 文件内容为准）
pub const DEFAULT_VCSIGNORE: &str = r#"# CarrotQuant VCS 忽略规则（支持完整 .gitignore 语法）
__pycache__/
*.pyc
*.pyo
*.pyd
.pytest_cache/
.ipynb_checkpoints/
.DS_Store
Thumbs.db
*.tmp
*.swp
*.swo
*.bak
"#;

/// 规范化路径字符串（移除 Windows \\?\ 前缀，统一使用正斜杠 /）
pub fn normalize_path_str(path: &Path) -> String {
    path.to_string_lossy()
        .replace(r"\\?\", "")
        .replace('\\', "/")
}

/// 生成新建工作区的默认 .vcsignore 文件内容
pub fn render_default_vcsignore() -> String {
    DEFAULT_VCSIGNORE.to_string()
}

/// 判断是否为 VCS 内部锁文件标记（不可通过 .vcsignore 覆盖）
pub fn is_lock_file_name(name: &str) -> bool {
    name == ".lock"
}

/// 判断是否为 VCS 原子操作产生的内部临时文件或目录
pub fn is_internal_temp_name(name: &str) -> bool {
    name.starts_with(".tmp_") || name.starts_with(".cqvcs.yaml.tmp_")
}

/// 判断相对路径是否命中 VCS 内核硬排除规则
pub fn should_skip_internal(rel_path: &Path, skip_lock: bool) -> bool {
    let Some(name) = rel_path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    is_internal_temp_name(name) || (skip_lock && is_lock_file_name(name))
}

/// 校验版本目录名或逻辑版本名（仅允许 ASCII 字母、数字、下划线与短横线）
pub fn validate_version_name(name: &str) -> Result<(), VcsError> {
    if name.is_empty() {
        return Err(VcsError::InvalidVersionName("版本名称不能为空".to_string()));
    }
    if !name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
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

/// 校验候选路径是否严格位于根目录内部（防 symlink 逃逸）
pub fn check_path_within(root: &Path, candidate: &Path) -> Result<PathBuf, VcsError> {
    if !root.exists() {
        return Ok(candidate.to_path_buf());
    }
    let canon_root = root.canonicalize().map_err(|e| VcsError::IoError(e.to_string()))?;

    if candidate.exists() {
        let canon_target = candidate
            .canonicalize()
            .map_err(|e| VcsError::IoError(e.to_string()))?;
        if !canon_target.starts_with(&canon_root) {
            return Err(VcsError::PathTraversal(format!(
                "路径越出允许根目录: {:?}",
                candidate
            )));
        }
        return Ok(canon_target);
    }

    let mut ancestor = candidate.parent();
    while let Some(dir) = ancestor {
        if dir.exists() {
            let canon_anc = dir
                .canonicalize()
                .map_err(|e| VcsError::IoError(e.to_string()))?;
            if !canon_anc.starts_with(&canon_root) {
                return Err(VcsError::PathTraversal(format!(
                    "路径越出允许根目录: {:?}",
                    candidate
                )));
            }
            break;
        }
        ancestor = dir.parent();
    }

    Ok(candidate.to_path_buf())
}

/// 安全解析根目录下的相对子路径（词法校验 + canonical 越界防御）
pub fn resolve_safe_child(root: &Path, rel_path: &str) -> Result<PathBuf, VcsError> {
    let clean_rel = sanitize_relative_path(rel_path)?;
    let candidate = root.join(&clean_rel);
    check_path_within(root, &candidate)?;
    Ok(candidate)
}

/// 读取工作区根目录的 .vcsignore 并返回解析错误提示（供 doctor 与 load_vcsignore 复用）
pub fn try_load_vcsignore(workspace_root: &Path) -> (Gitignore, Option<String>) {
    // 根锚定为空路径，确保传入相对于版本目录或工作区的 rel_path 时规则锚定一致
    let mut builder = GitignoreBuilder::new("");
    let ignore_file = workspace_root.join(".vcsignore");
    let mut parse_err = None;
    if ignore_file.is_file() {
        if let Some(err) = builder.add(&ignore_file) {
            parse_err = Some(err.to_string());
        }
    }
    let matcher = builder.build().unwrap_or_else(|e| {
        if parse_err.is_none() {
            parse_err = Some(e.to_string());
        }
        Gitignore::empty()
    });
    (matcher, parse_err)
}

/// 读取工作区根目录的 .vcsignore（使用 ignore crate 解析完整 .gitignore 语法，零隐藏硬编码规则）
pub fn load_vcsignore(workspace_root: &Path) -> Gitignore {
    let (matcher, err) = try_load_vcsignore(workspace_root);
    if let Some(msg) = err {
        tracing::warn!("解析 .vcsignore 存在无效规则: {}", msg);
    }
    matcher
}

/// 判断相对路径是否命中用户 .vcsignore 规则
pub fn is_ignored(matcher: &Gitignore, rel_path: &Path, is_dir: bool) -> bool {
    matcher
        .matched_path_or_any_parents(rel_path, is_dir)
        .is_ignore()
}

/// 单点权威遍历原语：遍历版本目录并统一应用内部硬排除与 .vcsignore 剪枝
pub fn walk_version_entries<'a>(
    root: &'a Path,
    matcher: &'a Gitignore,
    skip_lock: bool,
) -> impl Iterator<Item = Result<(DirEntry, PathBuf), VcsError>> + 'a {
    WalkDir::new(root)
        .into_iter()
        .filter_entry(move |entry| {
            let Ok(rel) = entry.path().strip_prefix(root) else {
                return true;
            };
            if rel.as_os_str().is_empty() {
                return true;
            }
            if should_skip_internal(rel, skip_lock) {
                return false;
            }
            !is_ignored(matcher, rel, entry.file_type().is_dir())
        })
        .filter_map(move |res| match res {
            Ok(entry) => {
                let rel = match entry.path().strip_prefix(root) {
                    Ok(r) if r.as_os_str().is_empty() => return None,
                    Ok(r) => r.to_path_buf(),
                    Err(e) => return Some(Err(VcsError::IoError(e.to_string()))),
                };
                Some(Ok((entry, rel)))
            }
            Err(e) => Some(Err(VcsError::IoError(format!("遍历目录失败: {}", e)))),
        })
}

/// 创建空版本目录（不预置任何框架特定模板文件）
pub fn create_empty_version_dir(version_dir: &Path) -> Result<(), VcsError> {
    fs::create_dir_all(version_dir)?;
    Ok(())
}

/// 在指定父目录下创建唯一临时目录（Drop 自动清理残留，前缀命中 .tmp_ 硬排除规则）
pub fn create_temp_dir_sibling(parent_dir: &Path, label: &str) -> Result<TempDir, VcsError> {
    tempfile::Builder::new()
        .prefix(&format!(".tmp_{}_", label))
        .tempdir_in(parent_dir)
        .map_err(|e| VcsError::IoError(format!("创建临时目录失败: {}", e)))
}

/// 原子移动目录：优先 rename，跨卷失败时降级为克隆后删除源目录
pub fn move_dir_atomic(src_dir: &Path, dst_dir: &Path) -> Result<(), VcsError> {
    if fs::rename(src_dir, dst_dir).is_ok() {
        return Ok(());
    }
    clone_version_dir(src_dir, dst_dir, &Gitignore::empty())?;
    fs::remove_dir_all(src_dir)?;
    Ok(())
}

/// 原子递归克隆策略目录（跳过 .lock、内部临时文件及 .vcsignore 命中项，就绪后原子重命名）
pub fn clone_version_dir(
    src_dir: &Path,
    dst_dir: &Path,
    matcher: &Gitignore,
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

    let parent_dir = dst_dir
        .parent()
        .ok_or_else(|| VcsError::IoError("无法获取目标父目录".to_string()))?;

    let temp_dir = create_temp_dir_sibling(parent_dir, "clone")?;

    for item in walk_version_entries(src_dir, matcher, true) {
        let (entry, rel_path) = item?;
        let target_sub_path = temp_dir.path().join(rel_path);

        if entry.file_type().is_dir() {
            fs::create_dir_all(&target_sub_path)?;
        } else if entry.file_type().is_file() {
            if let Some(p) = target_sub_path.parent() {
                fs::create_dir_all(p)?;
            }
            fs::copy(entry.path(), &target_sub_path)?;
        }
    }

    // persist_noclobber 不可跨目标覆盖，keep 后执行原子 rename 并在失败时回收
    let temp_path = temp_dir.keep();
    if let Err(e) = fs::rename(&temp_path, dst_dir) {
        let _ = fs::remove_dir_all(&temp_path);
        return Err(VcsError::IoError(format!("原子重命名目录失败: {}", e)));
    }

    Ok(())
}
