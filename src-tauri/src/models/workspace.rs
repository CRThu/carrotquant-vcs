use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::dag::DagGraph;
use super::version::{extract_version_number, VersionMeta};

/// 指标展示字段规则
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MetricFieldConfig {
    pub key: String,
    pub label: String,
}

/// 指标卡片展示配置（工作区级定制）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MetricDisplayConfig {
    pub source_file: String,
    #[serde(default)]
    pub fields: Vec<MetricFieldConfig>,
    /// 可选：指标对象内用于选择 profile 的点分路径（未命中时回退至 fields）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub match_key: Option<String>,
    /// 可选：match_key 取值到字段列表的映射（保持声明顺序）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profiles: Option<IndexMap<String, Vec<MetricFieldConfig>>>,
}

/// 根目录全局索引 cqvcs.yaml 的完整强类型契约 (SSOT)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorkspaceIndex {
    pub name: String,
    #[serde(default)]
    pub active_version: Option<String>,
    #[serde(default = "default_branch")]
    pub active_branch: String,
    #[serde(default = "default_next_id")]
    pub next_version_id: u64,
    #[serde(default)]
    pub metric_display: Option<MetricDisplayConfig>,
    #[serde(default)]
    pub branches: IndexMap<String, Option<String>>, // branch_name -> version_id (空分支为 null；严格保持分支创建先后时序)
    #[serde(default)]
    pub tags: IndexMap<String, String>, // tag_name -> version_id (严格保持标签打标先后时序)
    #[serde(default, serialize_with = "serialize_sorted_versions")]
    pub versions: HashMap<String, VersionMeta>, // version_id -> VersionMeta (按 version_sort_key 升序，非 v{N} 置末)
}

fn default_branch() -> String {
    "main".to_string()
}

fn default_next_id() -> u64 {
    1
}

/// 逻辑版本 ID 统一自然排序键（v{N} 按数字升序，非 v{N} 统一排末尾并按字典序稳定排序）
pub fn version_sort_key(version_id: &str) -> (u64, &str) {
    (extract_version_number(version_id).unwrap_or(u64::MAX), version_id)
}

/// 将版本列表严格按自然数字大小（v1, v2, ... v9, v10, v11）升序序列化写入 YAML
fn serialize_sorted_versions<S>(
    versions: &HashMap<String, VersionMeta>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    use serde::ser::SerializeMap;
    let mut sorted_entries: Vec<(&String, &VersionMeta)> = versions.iter().collect();
    sorted_entries.sort_by(|(a_id, _), (b_id, _)| version_sort_key(a_id).cmp(&version_sort_key(b_id)));

    let mut map = serializer.serialize_map(Some(sorted_entries.len()))?;
    for (k, v) in sorted_entries {
        map.serialize_entry(k, v)?;
    }
    map.end()
}

/// 工作区概览信息响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceOverview {
    pub active: bool,
    pub workspace_path: Option<String>,
    pub workspace: Option<WorkspaceIndex>,
    pub dag: Option<DagGraph>,
    pub recent_workspaces: Vec<String>,
}

/// 打开/切换工作区请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenWorkspaceRequest {
    pub path: String,
}

/// 物理扫描自愈响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReindexResponse {
    pub scanned_count: usize,
    pub fixed_nodes: usize,
    pub cleaned_broken_references: Vec<String>,
}

/// 目录项模型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirEntryItem {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
}

/// 系统目录浏览响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowseDirsResponse {
    pub current_path: String,
    pub parent_path: Option<String>,
    pub drives: Vec<String>,
    pub entries: Vec<DirEntryItem>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metric_display_backward_compat_and_profiles() {
        // 旧格式无 match_key / profiles，且含已移除的 format 字段时仍应向后兼容并丢弃未知字段
        let legacy_yaml = r#"
source_file: artifacts/metrics.yaml
fields:
  - key: sharpe
    label: Sharpe
    format: number
  - key: win_rate
    label: WinRate
    format: percent
"#;
        let legacy: MetricDisplayConfig = serde_yaml::from_str(legacy_yaml).unwrap();
        assert_eq!(legacy.match_key, None);
        assert_eq!(legacy.profiles, None);
        assert_eq!(legacy.fields.len(), 2);
        let serialized_legacy = serde_yaml::to_string(&legacy).unwrap();
        assert!(!serialized_legacy.contains("match_key"));
        assert!(!serialized_legacy.contains("profiles"));
        assert!(!serialized_legacy.contains("format"));

        // 新格式支持点分 match_key 与 profiles 映射并保持声明顺序
        let profiled_yaml = r#"
source_file: out/summary.json
match_key: meta.kind
fields:
  - key: score
    label: Score
profiles:
  alpha:
    - key: stats.ratio
      label: Ratio
  beta:
    - key: stats.rate
      label: Rate
"#;
        let parsed: MetricDisplayConfig = serde_yaml::from_str(profiled_yaml).unwrap();
        assert_eq!(parsed.match_key.as_deref(), Some("meta.kind"));
        let profiles = parsed.profiles.as_ref().unwrap();
        let keys: Vec<&str> = profiles.keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["alpha", "beta"]);
        assert_eq!(profiles["alpha"][0].key, "stats.ratio");

        let roundtrip: MetricDisplayConfig =
            serde_yaml::from_str(&serde_yaml::to_string(&parsed).unwrap()).unwrap();
        assert_eq!(roundtrip, parsed);

        // 严禁省略 source_file 时隐式回退默认值
        let missing_source = "fields:\n  - key: sharpe\n    label: Sharpe\n";
        assert!(serde_yaml::from_str::<MetricDisplayConfig>(missing_source).is_err());
    }
}

