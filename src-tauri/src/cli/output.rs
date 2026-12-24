use serde_json::Value;
use std::io::IsTerminal;
use std::path::Path;

use crate::core::file_ops;
use crate::core::index_manager::IndexManager;
use crate::models::{MetricDisplayConfig, MetricFieldConfig, VersionDetail};
use std::collections::HashMap;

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

/// 按点分路径读取嵌套指标值（优先直查同名扁平键，对齐前端 diffUtils.ts）
pub(super) fn get_nested_metric_value<'a>(obj: &'a Value, path: &str) -> Option<&'a Value> {
    if path.is_empty() {
        return None;
    }
    if let Value::Object(map) = obj {
        if let Some(direct) = map.get(path) {
            return Some(direct);
        }
    }
    let mut current = obj;
    for seg in path.split('.') {
        match current {
            Value::Object(map) => current = map.get(seg)?,
            Value::Array(arr) => {
                let idx = seg.parse::<usize>().ok()?;
                current = arr.get(idx)?;
            }
            _ => return None,
        }
    }
    Some(current)
}

/// 依据可选 match_key / profiles 解析当前版本展示字段（未命中回退默认 fields）
pub(super) fn resolve_metric_fields<'a>(
    metrics: Option<&Value>,
    config: &'a MetricDisplayConfig,
) -> &'a [MetricFieldConfig] {
    if let (Some(match_key), Some(profiles), Some(m)) =
        (config.match_key.as_deref(), config.profiles.as_ref(), metrics)
    {
        if let Some(matched) = get_nested_metric_value(m, match_key) {
            let profile_key = match matched {
                Value::String(s) => Some(s.clone()),
                Value::Number(n) => Some(n.to_string()),
                Value::Bool(b) => Some(b.to_string()),
                _ => None,
            };
            if let Some(key) = profile_key {
                if let Some(fields) = profiles.get(&key) {
                    return fields.as_slice();
                }
            }
        }
    }
    config.fields.as_slice()
}

/// 指标值原样转文本（不猜精度、不硬编码币种）
pub(super) fn format_metric_value(val: Option<&Value>) -> String {
    match val {
        None | Some(Value::Null) => "-".to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

/// 计算字符的终端显示宽度（零外部依赖覆盖常见 CJK、全角、零宽、组合附加符与常见 Emoji）
fn char_display_width(c: char) -> usize {
    if c.is_control() {
        return 0;
    }
    let cp = c as u32;
    if matches!(
        cp,
        0x0300..=0x036F
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x200B..=0x200F
            | 0x202A..=0x202E
            | 0x2060..=0x206F
            | 0x20D0..=0x20FF
            | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F
            | 0xFEFF
    ) {
        return 0;
    }
    let is_wide = matches!(
        cp,
        0x1100..=0x115F
            | 0x2600..=0x27BF
            | 0x2E80..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE19
            | 0xFE30..=0xFE6F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F300..=0x1FAFF
            | 0x20000..=0x2FFFD
            | 0x30000..=0x3FFFD
    );
    if is_wide { 2 } else { 1 }
}

fn str_display_width(s: &str) -> usize {
    s.chars().map(char_display_width).sum()
}

fn pad_to_width(s: &str, target_width: usize) -> String {
    let w = str_display_width(s);
    if w >= target_width {
        s.to_string()
    } else {
        let mut out = String::with_capacity(s.len() + (target_width - w));
        out.push_str(s);
        for _ in 0..(target_width - w) {
            out.push(' ');
        }
        out
    }
}

fn field_header(f: &MetricFieldConfig) -> String {
    let trimmed = f.label.trim();
    if trimmed.is_empty() {
        f.key.clone()
    } else {
        trimmed.to_string()
    }
}

/// 按声明顺序收集已知指标 key 的权威表头（默认 fields 优先，其后为 profiles 声明顺序）
fn build_label_index(cfg: &MetricDisplayConfig) -> HashMap<String, String> {
    let mut labels = HashMap::new();
    for f in &cfg.fields {
        labels.entry(f.key.clone()).or_insert_with(|| field_header(f));
    }
    if let Some(profiles) = cfg.profiles.as_ref() {
        for fields in profiles.values() {
            for f in fields {
                labels.entry(f.key.clone()).or_insert_with(|| field_header(f));
            }
        }
    }
    labels
}

/// 打印横向指标对比表（默认按 metric_display 规则筛选并原样展示；未配置规则或传 all 时全量扁平展开）
pub(super) fn print_metric_comparison(
    details: &[VersionDetail],
    metric_cfg: Option<&MetricDisplayConfig>,
    show_all: bool,
) {
    if details.is_empty() {
        println!("暂无可对比的版本");
        return;
    }

    let mut columns: Vec<(String, String)> = Vec::new(); // (key, header_label)
    let mut per_ver_metrics: Vec<HashMap<String, String>> = Vec::with_capacity(details.len());

    let has_rules = |cfg: &MetricDisplayConfig| {
        !cfg.fields.is_empty() || cfg.profiles.as_ref().is_some_and(|p| !p.is_empty())
    };
    let use_configured = !show_all && metric_cfg.is_some_and(has_rules);

    if use_configured {
        let cfg = metric_cfg.unwrap();
        let label_index = build_label_index(cfg);
        let mut seen = std::collections::HashSet::new();
        for d in details {
            let fields = resolve_metric_fields(d.metrics.as_ref(), cfg);
            let mut map = HashMap::new();
            for f in fields {
                if seen.insert(f.key.clone()) {
                    let header = label_index
                        .get(&f.key)
                        .cloned()
                        .unwrap_or_else(|| field_header(f));
                    columns.push((f.key.clone(), header));
                }
                let raw_val = d
                    .metrics
                    .as_ref()
                    .and_then(|m| get_nested_metric_value(m, &f.key));
                map.insert(f.key.clone(), format_metric_value(raw_val));
            }
            per_ver_metrics.push(map);
        }
        if columns.is_empty() {
            println!("当前配置未匹配到可展示的指标字段（使用 --all 查看全部指标键）");
            return;
        }
    } else {
        let mut all_keys: Vec<String> = Vec::new();
        for d in details {
            let mut map = HashMap::new();
            if let Some(m) = &d.metrics {
                let mut flat = Vec::new();
                flatten_metrics("", m, &mut flat);
                for (k, v) in flat {
                    if !all_keys.contains(&k) {
                        all_keys.push(k.clone());
                    }
                    map.insert(k, v);
                }
            }
            per_ver_metrics.push(map);
        }
        all_keys.sort();
        columns = all_keys.into_iter().map(|k| (k.clone(), k)).collect();
    }

    // 动态计算每列终端显示宽度，兼容中文标签与长数值
    let mut id_w = str_display_width("ID");
    let mut name_w = str_display_width("NAME");
    let mut branch_w = str_display_width("BRANCH");
    for d in details {
        id_w = id_w.max(str_display_width(&d.id));
        name_w = name_w.max(str_display_width(&d.meta.name));
        branch_w = branch_w.max(str_display_width(&d.meta.branch));
    }
    let mut col_widths: Vec<usize> = columns
        .iter()
        .map(|(_, header)| str_display_width(header))
        .collect();
    for m in &per_ver_metrics {
        for (idx, (k, _)) in columns.iter().enumerate() {
            let val = m.get(k).map(String::as_str).unwrap_or("-");
            col_widths[idx] = col_widths[idx].max(str_display_width(val));
        }
    }

    print!(
        "{}  {}  {}",
        pad_to_width("ID", id_w),
        pad_to_width("NAME", name_w),
        pad_to_width("BRANCH", branch_w)
    );
    for ((_, header), width) in columns.iter().zip(col_widths.iter()) {
        print!("  {}", pad_to_width(header, *width));
    }
    println!();
    for (d, m) in details.iter().zip(per_ver_metrics.iter()) {
        print!(
            "{}  {}  {}",
            pad_to_width(&d.id, id_w),
            pad_to_width(&d.meta.name, name_w),
            pad_to_width(&d.meta.branch, branch_w)
        );
        for ((k, _), width) in columns.iter().zip(col_widths.iter()) {
            let val = m.get(k).map(String::as_str).unwrap_or("-");
            print!("  {}", pad_to_width(val, *width));
        }
        println!();
    }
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
