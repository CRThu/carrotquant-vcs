use std::path::Path;
use std::process::Command;

use crate::errors::VcsError;

/// 外部工具与操作系统联动唤起器
pub struct SysLauncher;

impl SysLauncher {
    /// 安全唤起外部 IDE 打开指定策略版本目录
    pub fn open_ide(
        editor_command: &str,
        target_path: &Path,
    ) -> Result<(), VcsError> {
        if !target_path.exists() {
            return Err(VcsError::FileNotFound(format!(
                "目标路径不存在: {:?}",
                target_path
            )));
        }

        let cmd_name = if editor_command.trim().is_empty() {
            "code"
        } else {
            editor_command.trim()
        };

        #[cfg(target_os = "windows")]
        {
            // Windows 下通过 cmd.exe /c start 唤起以避免阻塞与终端弹窗
            let status = Command::new("cmd")
                .args(["/c", cmd_name, target_path.to_str().unwrap_or("")])
                .spawn();

            match status {
                Ok(_) => Ok(()),
                Err(e) => Err(VcsError::IoError(format!(
                    "唤起编辑器 '{}' 失败: {}",
                    cmd_name, e
                ))),
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            let status = Command::new(cmd_name)
                .arg(target_path)
                .spawn();

            match status {
                Ok(_) => Ok(()),
                Err(e) => Err(VcsError::IoError(format!(
                    "唤起编辑器 '{}' 失败: {}",
                    cmd_name, e
                ))),
            }
        }
    }

    /// 在系统资源管理器中打开指定目录
    pub fn open_explorer(target_path: &Path) -> Result<(), VcsError> {
        if !target_path.exists() {
            return Err(VcsError::FileNotFound(format!(
                "目标路径不存在: {:?}",
                target_path
            )));
        }

        #[cfg(target_os = "windows")]
        {
            let status = Command::new("explorer")
                .arg(target_path)
                .spawn();

            match status {
                Ok(_) => Ok(()),
                Err(e) => Err(VcsError::IoError(format!(
                    "打开资源管理器失败: {}",
                    e
                ))),
            }
        }

        #[cfg(target_os = "macos")]
        {
            let status = Command::new("open")
                .arg(target_path)
                .spawn();

            match status {
                Ok(_) => Ok(()),
                Err(e) => Err(VcsError::IoError(format!("打开 Finder 失败: {}", e))),
            }
        }

        #[cfg(target_os = "linux")]
        {
            let status = Command::new("xdg-open")
                .arg(target_path)
                .spawn();

            match status {
                Ok(_) => Ok(()),
                Err(e) => Err(VcsError::IoError(format!("打开文件管理器失败: {}", e))),
            }
        }
    }

    /// 唤起系统原生 Win32 IFileOpenDialog (OFD / FOS_PICKFOLDERS) 对话框
    pub fn pick_directory() -> Result<Option<String>, VcsError> {
        let folder = rfd::FileDialog::new()
            .set_title("选择量化策略工作区根目录")
            .pick_folder();

        match folder {
            Some(p) => Ok(Some(p.to_string_lossy().replace('\\', "/"))),
            None => Ok(None),
        }
    }
}
