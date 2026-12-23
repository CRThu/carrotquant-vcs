use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::errors::VcsError;
use crate::models::{ChangedFileInfo, DiffResponse, FileChangeStatus, FileDiffDetail};
use super::file_ops;

const MAX_DIFF_FILE_SIZE: u64 = 10 * 1024 * 1024; // 10MB 大文件防御限制
const COMPARE_CHUNK_SIZE: usize = 64 * 1024;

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
            if let Ok(file) = File::open(path) {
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

    /// 流式分块比对两个同大小文件是否字节完全一致（避免整文件读入内存）
    fn files_equal_streaming(a: &Path, b: &Path) -> Result<bool, VcsError> {
        let mut fa = File::open(a)?;
        let mut fb = File::open(b)?;
        let mut buf_a = vec![0u8; COMPARE_CHUNK_SIZE];
        let mut buf_b = vec![0u8; COMPARE_CHUNK_SIZE];

        loop {
            let n_a = fa.read(&mut buf_a)?;
            let n_b = fb.read(&mut buf_b)?;
            if n_a != n_b {
                return Ok(false);
            }
            if n_a == 0 {
                return Ok(true);
            }
            if buf_a[..n_a] != buf_b[..n_b] {
                return Ok(false);
            }
        }
    }

    /// 扫描版本目录并按内核跳过规则及 .vcsignore 剪枝收集文件清单
    fn collect_files(
        dir: &Path,
        matcher: &ignore::gitignore::Gitignore,
    ) -> Result<BTreeMap<String, (PathBuf, u64)>, VcsError> {
        let mut files = BTreeMap::new();
        for item in file_ops::walk_version_entries(dir, matcher, true) {
            let (entry, rel) = item?;
            if entry.file_type().is_file() {
                let norm_path = rel.to_string_lossy().replace('\\', "/");
                let size = entry
                    .metadata()
                    .map_err(|e| VcsError::IoError(e.to_string()))?
                    .len();
                files.insert(norm_path, (entry.path().to_path_buf(), size));
            }
        }
        Ok(files)
    }

    /// 读取单侧文件内容供文本 Diff（含大小上限保护）
    fn read_diff_text(path: &Path, is_binary: bool) -> String {
        if is_binary {
            return "[ 二进制文件，暂不支持直接文本比对 ]".to_string();
        }
        if !path.is_file() {
            return String::new();
        }
        match path.metadata() {
            Ok(meta) if meta.len() > MAX_DIFF_FILE_SIZE => {
                "[ 文件超出 10MB 限制，已跳过文本比对 ]".to_string()
            }
            Ok(_) => fs::read_to_string(path).unwrap_or_else(|_| "[ 非 UTF-8 文本 ]".to_string()),
            Err(_) => String::new(),
        }
    }

    /// 扫描两版本目录，计算变动文件列表与指定文件的 Monaco Diff 源码
    pub fn compute_diff(
        workspace_root: &Path,
        base_version: &str,
        target_version: &str,
        selected_file_path: Option<&str>,
    ) -> Result<DiffResponse, VcsError> {
        let base_dir = file_ops::resolve_safe_child(workspace_root, base_version)?;
        let target_dir = file_ops::resolve_safe_child(workspace_root, target_version)?;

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

        let ignore_matcher = file_ops::load_vcsignore(workspace_root);

        let base_files = Self::collect_files(&base_dir, &ignore_matcher)?;
        let target_files = Self::collect_files(&target_dir, &ignore_matcher)?;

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
                    } else if Self::files_equal_streaming(b_path, t_path)? {
                        (FileChangeStatus::Unchanged, is_bin, *b_sz, *t_sz)
                    } else {
                        (FileChangeStatus::Modified, is_bin, *b_sz, *t_sz)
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

        changed_files.sort_by(|a, b| a.path.cmp(&b.path));

        let file_diff = if let Some(req_path) = selected_file_path {
            let clean_rel = file_ops::sanitize_relative_path(req_path)?;
            let clean_str = clean_rel.to_string_lossy().replace('\\', "/");

            let b_path = file_ops::resolve_safe_child(&base_dir, &clean_str)?;
            let t_path = file_ops::resolve_safe_child(&target_dir, &clean_str)?;

            let is_binary = (b_path.exists() && Self::is_binary_file(&b_path))
                || (t_path.exists() && Self::is_binary_file(&t_path));

            let base_content = Self::read_diff_text(&b_path, is_binary);
            let target_content = Self::read_diff_text(&t_path, is_binary);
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
