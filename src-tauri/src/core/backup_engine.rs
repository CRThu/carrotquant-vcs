use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path};
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::errors::VcsError;
use crate::models::BackupItem;
use super::file_ops;

/// 灾备归档与自动备份引擎 (.backup/)
pub struct BackupEngine;

impl BackupEngine {
    /// 创建全库 ZIP 灾备快照
    pub fn create_backup(
        workspace_root: &Path,
        workspace_name: &str,
        note: Option<&str>,
    ) -> Result<BackupItem, VcsError> {
        let backup_dir = workspace_root.join(".backup");
        fs::create_dir_all(&backup_dir)?;

        let now = chrono::Local::now();
        let timestamp = now.format("%Y%m%d_%H%M%S").to_string();
        let safe_ws_name = workspace_name.replace(|c: char| !c.is_alphanumeric() && c != '_' && c != '-', "_");
        let zip_filename = format!("{}_{}_backup.zip", timestamp, safe_ws_name);
        let zip_path = backup_dir.join(&zip_filename);

        let file = File::create(&zip_path)?;
        let mut zip = ZipWriter::new(file);
        let options = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(0o755);

        let ignore_rules = file_ops::load_vcsignore(workspace_root);

        // 1. 打包 index.yaml
        let index_path = workspace_root.join("index.yaml");
        if index_path.is_file() {
            zip.start_file("index.yaml", options)?;
            let mut f = File::open(index_path)?;
            let mut buf = Vec::new();
            f.read_to_end(&mut buf)?;
            zip.write_all(&buf)?;
        }

        // 2. 打包 .vcsignore (若存在)
        let vcsignore_path = workspace_root.join(".vcsignore");
        if vcsignore_path.is_file() {
            zip.start_file(".vcsignore", options)?;
            let mut f = File::open(vcsignore_path)?;
            let mut buf = Vec::new();
            f.read_to_end(&mut buf)?;
            zip.write_all(&buf)?;
        }

        // 3. 递归打包工作区中所有策略版本目录
        for entry in fs::read_dir(workspace_root)?.filter_map(|e| e.ok()) {
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                let dir_name = entry.file_name().to_string_lossy().to_string();
                if dir_name.starts_with('.') || dir_name == "node_modules" || dir_name == "target" || dir_name == "bin" {
                    continue;
                }
                for sub_entry in WalkDir::new(entry.path()).into_iter().filter_map(|e| e.ok()) {
                    let entry_path = sub_entry.path();
                    let rel = entry_path.strip_prefix(workspace_root).unwrap();

                    // 检查忽略规则
                    if file_ops::is_ignored(rel, &ignore_rules) {
                        continue;
                    }

                    let norm_rel = rel.to_string_lossy().replace('\\', "/");

                    if sub_entry.file_type().is_dir() {
                        zip.add_directory(&norm_rel, options)?;
                    } else if sub_entry.file_type().is_file() {
                        zip.start_file(&norm_rel, options)?;
                        let mut f = File::open(entry_path)?;
                        let mut buf = Vec::new();
                        f.read_to_end(&mut buf)?;
                        zip.write_all(&buf)?;
                    }
                }
            }
        }

        zip.finish().map_err(|e| VcsError::IoError(format!("ZIP 写入结束失败: {}", e)))?;

        let size_bytes = fs::metadata(&zip_path)?.len();

        // 记录备注 sidecar
        if let Some(note_text) = note {
            let note_path = backup_dir.join(format!("{}.note", zip_filename));
            let _ = fs::write(note_path, note_text);
        }

        Ok(BackupItem {
            filename: zip_filename,
            created_at: now.format("%Y-%m-%d %H:%M:%S").to_string(),
            size_bytes,
            note: note.map(|s| s.to_string()),
        })
    }

    /// 列出所有备份包
    pub fn list_backups(workspace_root: &Path) -> Result<Vec<BackupItem>, VcsError> {
        let backup_dir = workspace_root.join(".backup");
        if !backup_dir.is_dir() {
            return Ok(Vec::new());
        }

        let mut list = Vec::new();
        for entry in fs::read_dir(&backup_dir)?.filter_map(|e| e.ok()) {
            if entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                let filename = entry.file_name().to_string_lossy().to_string();
                if filename.ends_with(".zip") {
                    let meta = entry.metadata()?;
                    let size_bytes = meta.len();

                    let note_path = backup_dir.join(format!("{}.note", filename));
                    let note = fs::read_to_string(note_path).ok();

                    // 从文件名解析时间 (形如 20260826_152000_...)
                    let created_at = if filename.len() >= 15 {
                        let date_part = &filename[0..8];
                        let time_part = &filename[9..15];
                        format!(
                            "{}-{}-{} {}:{}:{}",
                            &date_part[0..4],
                            &date_part[4..6],
                            &date_part[6..8],
                            &time_part[0..2],
                            &time_part[2..4],
                            &time_part[4..6]
                        )
                    } else {
                        "未知时间".to_string()
                    };

                    list.push(BackupItem {
                        filename,
                        created_at,
                        size_bytes,
                        note,
                    });
                }
            }
        }

        list.sort_by(|a, b| b.filename.cmp(&a.filename));
        Ok(list)
    }

    /// 一键还原指定历史备份
    pub fn restore_backup(workspace_root: &Path, filename: &str) -> Result<(), VcsError> {
        let zip_path = workspace_root.join(".backup").join(filename);
        if !zip_path.is_file() {
            return Err(VcsError::BackupNotFound(format!("备份包不存在: {}", filename)));
        }

        let file = File::open(&zip_path)?;
        let mut archive = ZipArchive::new(file)
            .map_err(|e| VcsError::IoError(format!("打开 ZIP 归档失败: {}", e)))?;

        // 预防 ZipSlip 漏洞
        for i in 0..archive.len() {
            let item = archive.by_index(i).map_err(|e| VcsError::IoError(e.to_string()))?;
            let name = item.name();
            for comp in Path::new(name).components() {
                match comp {
                    Component::Normal(_) | Component::CurDir => {}
                    Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                        return Err(VcsError::PathTraversal(format!(
                            "备份包中含有非法恶意路径: {}",
                            name
                        )));
                    }
                }
            }
        }

        // 先清理当前工作区所有策略版本目录
        if let Ok(entries) = fs::read_dir(workspace_root) {
            for entry in entries.filter_map(|e| e.ok()) {
                if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    let dir_name = entry.file_name().to_string_lossy().to_string();
                    if !dir_name.starts_with('.') && dir_name != "node_modules" && dir_name != "target" && dir_name != "bin" {
                        let _ = fs::remove_dir_all(entry.path());
                    }
                }
            }
        }

        // 解压文件
        for i in 0..archive.len() {
            let mut item = archive.by_index(i).map_err(|e| VcsError::IoError(e.to_string()))?;
            let enclosed = match item.enclosed_name() {
                Some(path) => path.to_path_buf(),
                None => continue,
            };

            // 兼容旧备份中可能包含 strategies/ 前缀的情况
            let outpath = if let Ok(stripped) = enclosed.strip_prefix("strategies") {
                workspace_root.join(stripped)
            } else {
                workspace_root.join(&enclosed)
            };

            if item.name().ends_with('/') {
                fs::create_dir_all(&outpath)?;
            } else {
                if let Some(p) = outpath.parent() {
                    if !p.exists() {
                        fs::create_dir_all(p)?;
                    }
                }
                let mut outfile = File::create(&outpath)?;
                std::io::copy(&mut item, &mut outfile)?;
            }
        }

        Ok(())
    }
}
