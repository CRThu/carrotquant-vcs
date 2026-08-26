use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::errors::VcsError;
use crate::models::{
    ChangedFileInfo, DiffResponse, FileChangeStatus, FileDiffDetail,
};
use super::file_ops;

const MAX_DIFF_FILE_SIZE: u64 = 10 * 1024 * 1024; // 10MB 大文件防御限制

/// 差异比对与变动提取引擎
pub struct DiffEngine;

impl DiffEngine {
    /// 判定文件是否为二进制文件（通过扩展名与头部字节扫描）
    pub fn is_binary_file(path: &Path) -> bool {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_default();

        let binary_exts = [
            "png", "jpg", "jpeg", "gif", "bmp", "ico", "webp", "pdf", "pkl", "pickle", "bin",
            "parquet", "feather", "exe", "dll", "so", "dylib", "zip", "tar", "gz", "7z", "pyc",
            "woff", "woff2", "ttf", "eot",
        ];

        if binary_exts.contains(&ext.as_str()) {
            return true;
        }

        // 读取前 8KB 探测是否存在 \0 空字节
        if path.is_file() {
            if let Ok(file) = fs::File::open(path) {
                use std::io::Read;
                let mut buffer = [0u8; 8192];
                let mut handle = file.take(8192);
                if let Ok(n) = handle.read(&mut buffer) {
                    if buffer[..n].contains(&0) {
                        return true;
                    }
                }
            }
        }

        false
    }

    /// 推导 Monaco Editor 语法高亮语言
    pub fn infer_monaco_language(path: &str) -> String {
        let p = Path::new(path);
        let ext = p
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_default();

        match ext.as_str() {
            "py" | "pyw" => "python".to_string(),
            "yaml" | "yml" => "yaml".to_string(),
            "json" => "json".to_string(),
            "md" | "markdown" => "markdown".to_string(),
            "csv" | "tsv" => "csv".to_string(),
            "sql" => "sql".to_string(),
            "sh" | "bash" | "ps1" => "shell".to_string(),
            "rs" => "rust".to_string(),
            "ts" | "tsx" => "typescript".to_string(),
            "js" | "jsx" => "javascript".to_string(),
            "html" | "htm" => "html".to_string(),
            "css" => "css".to_string(),
            _ => "plaintext".to_string(),
        }
    }

    /// 扫描两版本目录，计算变动文件列表与指定文件的 Monaco Diff 源码
    pub fn compute_diff(
        workspace_root: &Path,
        base_version: &str,
        target_version: &str,
        selected_file_path: Option<&str>,
    ) -> Result<DiffResponse, VcsError> {
        let base_dir = workspace_root.join("strategies").join(base_version);
        let target_dir = workspace_root.join("strategies").join(target_version);

        if !base_dir.is_dir() {
            return Err(VcsError::VersionNotFound(format!(
                "基准策略目录不存在: {:?}",
                base_dir
            )));
        }
        if !target_dir.is_dir() {
            return Err(VcsError::VersionNotFound(format!(
                "目标策略目录不存在: {:?}",
                target_dir
            )));
        }

        let ignore_rules = file_ops::load_vcsignore(workspace_root);

        // 1. 扫描 base 目录下的所有文件
        let mut base_files: BTreeMap<String, (PathBuf, u64)> = BTreeMap::new();
        for entry in WalkDir::new(&base_dir).into_iter().filter_map(|e| e.ok()) {
            if entry.file_type().is_file() {
                let rel = entry.path().strip_prefix(&base_dir).unwrap();
                if file_ops::is_ignored(rel, &ignore_rules) {
                    continue;
                }
                let norm_path = rel.to_string_lossy().replace('\\', "/");
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                base_files.insert(norm_path, (entry.path().to_path_buf(), size));
            }
        }

        // 2. 扫描 target 目录下的所有文件
        let mut target_files: BTreeMap<String, (PathBuf, u64)> = BTreeMap::new();
        for entry in WalkDir::new(&target_dir).into_iter().filter_map(|e| e.ok()) {
            if entry.file_type().is_file() {
                let rel = entry.path().strip_prefix(&target_dir).unwrap();
                if file_ops::is_ignored(rel, &ignore_rules) {
                    continue;
                }
                let norm_path = rel.to_string_lossy().replace('\\', "/");
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                target_files.insert(norm_path, (entry.path().to_path_buf(), size));
            }
        }

        // 3. 汇总全集路径并计算状态
        let mut all_paths: HashSet<String> = HashSet::new();
        for p in base_files.keys() {
            all_paths.insert(p.clone());
        }
        for p in target_files.keys() {
            all_paths.insert(p.clone());
        }

        let mut changed_files = Vec::new();

        for rel_path in &all_paths {
            let base_info = base_files.get(rel_path);
            let target_info = target_files.get(rel_path);

            let (status, is_binary, base_size, target_size) = match (base_info, target_info) {
                (Some((b_path, b_sz)), None) => {
                    let is_bin = Self::is_binary_file(b_path);
                    (FileChangeStatus::Deleted, is_bin, *b_sz, 0)
                }
                (None, Some((t_path, t_sz))) => {
                    let is_bin = Self::is_binary_file(t_path);
                    (FileChangeStatus::Added, is_bin, 0, *t_sz)
                }
                (Some((b_path, b_sz)), Some((t_path, t_sz))) => {
                    let is_bin = Self::is_binary_file(b_path) || Self::is_binary_file(t_path);
                    if b_sz != t_sz {
                        (FileChangeStatus::Modified, is_bin, *b_sz, *t_sz)
                    } else {
                        // 大小相同，比对内容哈希/字节
                        let b_bytes = fs::read(b_path).unwrap_or_default();
                        let t_bytes = fs::read(t_path).unwrap_or_default();
                        if b_bytes == t_bytes {
                            (FileChangeStatus::Unchanged, is_bin, *b_sz, *t_sz)
                        } else {
                            (FileChangeStatus::Modified, is_bin, *b_sz, *t_sz)
                        }
                    }
                }
                (None, None) => continue,
            };

            changed_files.push(ChangedFileInfo {
                path: rel_path.clone(),
                status,
                is_binary,
                base_size,
                target_size,
            });
        }

        // 按照路径字典序排序
        changed_files.sort_by(|a, b| a.path.cmp(&b.path));

        // 4. 若指定了 selected_file_path，提取详细 diff 文本
        let file_diff = if let Some(req_path) = selected_file_path {
            let clean_rel = file_ops::sanitize_relative_path(req_path)?;
            let clean_str = clean_rel.to_string_lossy().replace('\\', "/");

            let b_path = base_dir.join(&clean_rel);
            let t_path = target_dir.join(&clean_rel);

            let is_binary = (b_path.exists() && Self::is_binary_file(&b_path))
                || (t_path.exists() && Self::is_binary_file(&t_path));

            let base_content = if is_binary {
                "[ 二进制文件，暂不支持直接文本比对 ]".to_string()
            } else if b_path.is_file() {
                if let Ok(meta) = b_path.metadata() {
                    if meta.len() > MAX_DIFF_FILE_SIZE {
                        "[ 文件超出 10MB 限制，已跳过文本比对 ]".to_string()
                    } else {
                        fs::read_to_string(&b_path).unwrap_or_else(|_| "[ 非 UTF-8 文本 ]".to_string())
                    }
                } else {
                    "".to_string()
                }
            } else {
                "".to_string()
            };

            let target_content = if is_binary {
                "[ 二进制文件，暂不支持直接文本比对 ]".to_string()
            } else if t_path.is_file() {
                if let Ok(meta) = t_path.metadata() {
                    if meta.len() > MAX_DIFF_FILE_SIZE {
                        "[ 文件超出 10MB 限制，已跳过文本比对 ]".to_string()
                    } else {
                        fs::read_to_string(&t_path).unwrap_or_else(|_| "[ 非 UTF-8 文本 ]".to_string())
                    }
                } else {
                    "".to_string()
                }
            } else {
                "".to_string()
            };

            let language = Self::infer_monaco_language(&clean_str);

            Some(FileDiffDetail {
                path: clean_str,
                base_content,
                target_content,
                language,
                is_binary,
            })
        } else {
            None
        };

        Ok(DiffResponse {
            base_version: base_version.to_string(),
            target_version: target_version.to_string(),
            changed_files,
            file_diff,
        })
    }
}
