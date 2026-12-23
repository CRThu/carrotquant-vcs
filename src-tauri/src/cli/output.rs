use serde_json::Value;
use std::path::Path;

use crate::core::file_ops;
use crate::core::index_manager::IndexManager;
use crate::errors::VcsError;
use crate::models::VersionDetail;

/// 规范化绝对路径字符串（移除 Windows \\?\ 前缀，统一斜杠）
pub(super) fn normalize_abs_path(path: &Path) -> String {
    let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    file_ops::normalize_path_str(&resolved)
}

/// 构造版本目录绝对路径
pub(super) fn version_abs_path(ws_path: &Path, detail: &VersionDetail) -> String {
    let dir_name = IndexManager::version_dir_name(&detail.id, &detail.meta);
    normalize_abs_path(&ws_path.join(dir_name))
}

/// 将 VersionDetail 转为含 abs_path 的扁平 JSON 对象
pub(super) fn version_detail_json(ws_path: &Path, detail: &VersionDetail) -> Result<Value, VcsError> {
    let mut val = serde_json::to_value(detail)?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert(
            "abs_path".to_string(),
            Value::String(version_abs_path(ws_path, detail)),
        );
    }
    Ok(val)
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

/// 统一 JSON / 人类可读双轨输出（JSON 模式统一紧凑单行，便于管道与 Agent 解析）
pub(super) fn emit<F: FnOnce()>(json_mode: bool, value: Value, print_text: F) {
    if json_mode {
        println!("{}", value);
    } else {
        print_text();
    }
}

/// 统一输出 `{ "success": true, ... }` 或单行文本消息
pub(super) fn emit_ok(json_mode: bool, extra: Value, message: &str) {
    let mut obj = match extra {
        Value::Object(m) => m,
        _ => serde_json::Map::new(),
    };
    obj.insert("success".to_string(), Value::Bool(true));
    emit(json_mode, Value::Object(obj), || println!("{}", message));
}
