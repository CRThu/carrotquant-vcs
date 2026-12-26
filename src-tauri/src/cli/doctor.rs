use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use crate::core::dag_engine::DagEngine;
use crate::core::file_ops;
use crate::core::index_manager::IndexManager;
use crate::core::lock_manager;
use crate::errors::VcsError;

/// 只读工作区健康体检：单次解析 .vcsignore，检测环路、悬空引用、重复目录名、孤儿锁与未纳管目录
pub(super) fn run_doctor(
    ws_path: &Path,
    index_mgr: &IndexManager,
) -> Result<(bool, Vec<Value>), VcsError> {
    let index = index_mgr.read_index(ws_path)?;
    let mut issues: Vec<Value> = Vec::new();

    if let Err(e) = DagEngine::detect_cycle(&index.versions) {
        issues.push(json!({ "kind": "dag_cycle", "message": e.to_string() }));
    }

    let mut name_map: HashMap<String, Vec<String>> = HashMap::new();
    let mut registered_dirs: HashSet<String> = HashSet::new();
    for (ver_id, meta) in &index.versions {
        let dir_name = IndexManager::version_dir_name(ver_id, meta).to_string();
        let dir_key = file_ops::normalize_name_key(&dir_name);
        name_map.entry(dir_key.clone()).or_default().push(ver_id.clone());
        registered_dirs.insert(dir_key);
        let name_check = if ver_id.eq_ignore_ascii_case("HEAD") {
            Err(VcsError::InvalidVersionName(
                "逻辑版本 ID 不能为保留引用名 'HEAD'".to_string(),
            ))
        } else if !meta.dir.is_empty() {
            if meta.dir.eq_ignore_ascii_case("HEAD") {
                Err(VcsError::InvalidVersionName(
                    "版本目录名不能为保留引用名 'HEAD'".to_string(),
                ))
            } else if meta.dir == *ver_id {
                file_ops::validate_safe_id(&meta.dir)
            } else {
                file_ops::validate_version_dir(&meta.dir)
            }
        } else {
            file_ops::validate_safe_id(ver_id)
        };
        match file_ops::sanitize_relative_path(&dir_name).and_then(|p| {
            name_check?;
            Ok(p)
        }) {
            Err(e) => {
                issues.push(json!({
                    "kind": "invalid_meta_dir",
                    "version_id": ver_id,
                    "dir_name": dir_name,
                    "message": format!("版本 '{}' 的目录配置 '{}' 非法或越界: {}", ver_id, dir_name, e),
                }));
            }
            Ok(clean_rel) => {
                // 先于 resolve_version_dir / canonicalize 检测原始路径，避免工作区内 symlink 被解引用漏报
                let raw_abs = ws_path.join(&clean_rel);
                match file_ops::is_symlink_or_reparse(&raw_abs) {
                    Ok(true) => {
                        issues.push(json!({
                            "kind": "symlink_version_dir",
                            "version_id": ver_id,
                            "dir_name": dir_name,
                            "message": format!("版本 '{}' 的物理目录 '{}' 为符号链接或重解析点", ver_id, dir_name),
                        }));
                    }
                    Err(e) => {
                        issues.push(json!({
                            "kind": "unreadable_version_dir",
                            "version_id": ver_id,
                            "dir_name": dir_name,
                            "message": format!("无法读取版本 '{}' 的物理目录 '{}' 属性: {}", ver_id, dir_name, e),
                        }));
                    }
                    Ok(false) => match IndexManager::resolve_version_dir(ws_path, ver_id, meta) {
                        Err(e) => {
                            issues.push(json!({
                                "kind": "invalid_meta_dir",
                                "version_id": ver_id,
                                "dir_name": dir_name,
                                "message": format!("版本 '{}' 的目录配置 '{}' 非法或越界: {}", ver_id, dir_name, e),
                            }));
                        }
                        Ok(abs_dir) => {
                            if !abs_dir.is_dir() {
                                issues.push(json!({
                                    "kind": "missing_version_dir",
                                    "version_id": ver_id,
                                    "dir_name": dir_name,
                                    "message": format!("索引登记版本 '{}' 对应的物理目录 '{}' 不存在", ver_id, dir_name),
                                }));
                            }
                        }
                    },
                }
            }
        }
        for parent_id in &meta.parents {
            if !index.versions.contains_key(parent_id) {
                issues.push(json!({
                    "kind": "dangling_parent",
                    "version_id": ver_id,
                    "target": parent_id,
                    "message": format!("版本 '{}' 的父引用 '{}' 不存在于 versions 中", ver_id, parent_id),
                }));
            }
        }
        if !index.branches.contains_key(&meta.branch) {
            issues.push(json!({
                "kind": "dangling_meta_branch",
                "version_id": ver_id,
                "branch": meta.branch,
                "message": format!("版本 '{}' 的所属分支 '{}' 不存在于 branches 中", ver_id, meta.branch),
            }));
        }
    }
    if !index.branches.contains_key(&index.active_branch) {
        issues.push(json!({
            "kind": "dangling_active_branch",
            "branch": index.active_branch,
            "message": format!("active_branch '{}' 不存在于 branches 中", index.active_branch),
        }));
    }
    for (name, vids) in name_map {
        if vids.len() > 1 {
            issues.push(json!({
                "kind": "duplicate_dir_name",
                "dir_name": name,
                "versions": vids,
                "message": format!("多个逻辑版本共享同一物理目录名 '{}': {:?}", name, vids),
            }));
        }
    }

    for (b_name, b_ver) in &index.branches {
        if let Some(ver_id) = b_ver.as_deref() {
            if !index.versions.contains_key(ver_id) {
                issues.push(json!({
                    "kind": "dangling_branch",
                    "branch": b_name,
                    "target": ver_id,
                    "message": format!("分支 '{}' 指向不存在的版本 '{}'", b_name, ver_id),
                }));
            }
        }
    }
    for (t_name, t_ver) in &index.tags {
        if !index.versions.contains_key(t_ver) {
            issues.push(json!({
                "kind": "dangling_tag",
                "tag": t_name,
                "target": t_ver,
                "message": format!("标签 '{}' 指向不存在的版本 '{}'", t_name, t_ver),
            }));
        }
    }
    if let Some(act) = &index.active_version {
        if !index.versions.contains_key(act) {
            issues.push(json!({
                "kind": "dangling_head",
                "target": act,
                "message": format!("active_version '{}' 不存在于 versions 中", act),
            }));
        }
    }

    let (ignore_matcher, ignore_err) = file_ops::try_load_vcsignore(ws_path);
    if let Some(err) = ignore_err {
        issues.push(json!({
            "kind": "invalid_vcsignore",
            "message": format!(".vcsignore 存在解析错误: {}", err),
        }));
    }

    for entry in fs::read_dir(ws_path)? {
        let entry = entry?;
        let dir_name = entry.file_name().to_string_lossy().to_string();
        let file_type = match entry.file_type() {
            Ok(t) => t,
            Err(e) => {
                issues.push(json!({
                    "kind": "unreadable_entry",
                    "dir_name": dir_name,
                    "message": format!("无法读取工作区条目 '{}' 属性: {}", dir_name, e),
                }));
                continue;
            }
        };
        if !file_type.is_dir() {
            continue;
        }
        if dir_name.starts_with('.') || registered_dirs.contains(&file_ops::normalize_name_key(&dir_name)) {
            continue;
        }
        match file_ops::is_symlink_or_reparse(&entry.path()) {
            Ok(true) => continue,
            Err(e) => {
                issues.push(json!({
                    "kind": "unreadable_entry",
                    "dir_name": dir_name,
                    "message": format!("无法读取未纳管目录 '{}' 属性: {}", dir_name, e),
                }));
                continue;
            }
            Ok(false) => {}
        }
        if lock_manager::is_locked(&entry.path()) {
            issues.push(json!({
                "kind": "orphan_lock",
                "dir_name": dir_name,
                "message": format!("未纳管目录 '{}' 内发现孤儿 .lock 文件", dir_name),
            }));
        }
        if !file_ops::is_ignored(&ignore_matcher, Path::new(&dir_name), true) {
            if file_ops::validate_version_dir(&dir_name).is_err() {
                issues.push(json!({
                    "kind": "invalid_dir_name",
                    "dir_name": dir_name,
                    "message": format!("未纳管顶层目录 '{}' 名称非法或为保留引用名，reindex 会跳过（请重命名或加入 .vcsignore）", dir_name),
                }));
            } else {
                issues.push(json!({
                    "kind": "untracked_dir",
                    "dir_name": dir_name,
                    "message": format!("发现未纳管顶层目录 '{}'（可运行 reindex 纳入或加入 .vcsignore）", dir_name),
                }));
            }
        }
    }

    Ok((issues.is_empty(), issues))
}
