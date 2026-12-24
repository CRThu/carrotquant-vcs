use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use crate::core::index_manager::IndexManager;
use crate::errors::VcsError;
use crate::models::{ChangedFileInfo, DiffResponse, FileChangeStatus, FileDiffDetail, WorkspaceIndex};
use super::file_ops;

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

    /// 读取单侧文件内容供文本 Diff（含大小上限保护）
    fn read_diff_text(path: &Path, is_binary: bool) -> String {
        if is_binary {
            return "[ 二进制文件，暂不支持直接文本比对 ]".to_string();
        }
        if !path.is_file() {
            return String::new();
        }
        match path.metadata() {
            Ok(meta) if meta.len() > file_ops::MAX_TEXT_FILE_SIZE => {
                format!(
                    "[ 文件超出 {}MB 限制，已跳过文本比对 ]",
                    file_ops::MAX_TEXT_FILE_SIZE / (1024 * 1024)
                )
            }
            Ok(_) => match fs::read_to_string(path) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
                    "[ 非 UTF-8 文本 ]".to_string()
                }
                Err(e) => format!("[ 读取文件失败: {} ]", e),
            },
            Err(e) => format!("[ 获取文件元数据失败: {} ]", e),
        }
    }

    /// 单点权威按逻辑引用计算差异（供 CLI 与 REST 共享，消除外层重复引用解析与覆写）
    pub fn compute_diff_for_refs(
        workspace_root: &Path,
        index: &WorkspaceIndex,
        base_ref: &str,
        target_ref: &str,
        selected_file_path: Option<&str>,
    ) -> Result<DiffResponse, VcsError> {
        let (base_id, base_dir) =
            IndexManager::resolve_version_entry(workspace_root, index, base_ref)?;
        let (target_id, target_dir) =
            IndexManager::resolve_version_entry(workspace_root, index, target_ref)?;
        Self::compute_diff_dirs(
            workspace_root,
            &base_id,
            &base_dir,
            &target_id,
            &target_dir,
            selected_file_path,
        )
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
        Self::compute_diff_dirs(
            workspace_root,
            base_version,
            &base_dir,
            target_version,
            &target_dir,
            selected_file_path,
        )
    }

    fn compute_diff_dirs(
        workspace_root: &Path,
        base_label: &str,
        base_dir: &Path,
        target_label: &str,
        target_dir: &Path,
        selected_file_path: Option<&str>,
    ) -> Result<DiffResponse, VcsError> {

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

        let base_files = file_ops::collect_dir_files(&base_dir, &ignore_matcher, true)?;
        let target_files = file_ops::collect_dir_files(&target_dir, &ignore_matcher, true)?;

        let all_paths: BTreeSet<&str> = base_files
            .keys()
            .chain(target_files.keys())
            .map(String::as_str)
            .collect();

        let mut changed_files = Vec::with_capacity(all_paths.len());

        for rel_path in all_paths {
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
                path: rel_path.to_string(),
                status,
                is_binary,
                base_size,
                target_size,
            });
        }

        let file_diff = if let Some(req_path) = selected_file_path {
            let (clean_rel, b_path) = file_ops::resolve_readable_file(&base_dir, req_path, true)?;
            let (_, t_path) = file_ops::resolve_readable_file(&target_dir, req_path, true)?;
            let clean_str = file_ops::normalize_path_str(&clean_rel);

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
            base_version: base_label.to_string(),
            target_version: target_label.to_string(),
            changed_files,
            file_diff,
        })
    }
}
