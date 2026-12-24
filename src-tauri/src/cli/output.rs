use serde_json::Value;
use std::io::IsTerminal;
use std::path::Path;

use crate::core::file_ops;
use crate::core::index_manager::IndexManager;
use crate::models::VersionDetail;

/// 按 no-color.org 规范：仅当 NO_COLOR 存在且非空时禁用 ANSI 着色
fn no_color_set() -> bool {
    std::env::var_os("NO_COLOR")
        .map(|v| !v.is_empty())
        .unwrap_or(false)
}

fn paint_if(text: &str, code: &str, is_tty: bool) -> String {
    if is_tty && !no_color_set() {
        format!("\x1b[{}m{}\x1b[0m", code, text)
    } else {
        text.to_string()
    }
}

/// 按 stdout TTY 状态施加 ANSI 颜色
pub(super) fn paint(text: &str, code: &str) -> String {
    paint_if(text, code, std::io::stdout().is_terminal())
}

/// 按 stderr TTY 状态施加 ANSI 颜色
pub(super) fn paint_err(text: &str, code: &str) -> String {
    paint_if(text, code, std::io::stderr().is_terminal())
}

/// 规范化绝对路径字符串（复用 file_ops 单一实现）
pub(super) fn normalize_abs_path(path: &Path) -> String {
    file_ops::normalize_abs_path(path)
}

/// 构造版本目录绝对路径
pub(super) fn version_abs_path(ws_path: &Path, detail: &VersionDetail) -> String {
    let dir_name = IndexManager::version_dir_name(&detail.id, &detail.meta);
    normalize_abs_path(&ws_path.join(dir_name))
}

/// 指标对象扁平化用于对比表列收集
pub(super) fn flatten_metrics(prefix: &str, val: &Value, out: &mut Vec<(String, String)>) {
    match val {
        Value::Object(map) => {
            for (k, v) in map {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{}.{}", prefix, k)
                };
                flatten_metrics(&key, v, out);
            }
        }
        Value::Null => out.push((prefix.to_string(), "-".to_string())),
        Value::String(s) => out.push((prefix.to_string(), s.clone())),
        other => out.push((prefix.to_string(), other.to_string())),
    }
}
