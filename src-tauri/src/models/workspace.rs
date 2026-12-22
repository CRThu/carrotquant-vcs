use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::dag::DagGraph;
use super::version::VersionMeta;

/// 指标展示字段规则
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MetricFieldConfig {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub format: Option<String>, // e.g. "percent", "number", "currency"
}

/// 指标卡片展示配置（工作区级定制）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MetricDisplayConfig {
    #[serde(default = "default_metric_source")]
    pub source_file: String, // 默认为 "artifacts/metrics.yaml"
    #[serde(default)]
    pub fields: Vec<MetricFieldConfig>,
    /// 可选：指标对象内用于选择 profile 的点分路径（未命中时回退至 fields）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub match_key: Option<String>,
    /// 可选：match_key 取值到字段列表的映射（保持声明顺序）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profiles: Option<IndexMap<String, Vec<MetricFieldConfig>>>,
}

fn default_metric_source() -> String {
    "artifacts/metrics.yaml".to_string()
}

impl Default for MetricDisplayConfig {
    fn default() -> Self {
        Self {
            source_file: default_metric_source(),
            fields: vec![
                MetricFieldConfig {
                    key: "sharpe".to_string(),
                    label: "Sharpe".to_string(),
                    format: None,
                },
                MetricFieldConfig {
                    key: "max_drawdown".to_string(),
                    label: "MaxDD".to_string(),
                    format: Some("percent".to_string()),
                },
                MetricFieldConfig {
                    key: "win_rate".to_string(),
                    label: "Win".to_string(),
                    format: Some("percent".to_string()),
                },
            ],
            match_key: None,
            profiles: None,
        }
    }
}

/// 根目录全局索引 index.yaml 的完整强类型契约 (SSOT)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorkspaceIndex {
    pub workspace_name: String,
    #[serde(default)]
    pub active_version: Option<String>,
    #[serde(default = "default_branch")]
    pub active_branch: String,
    #[serde(default = "default_next_id")]
    pub next_version_id: u64,
    #[serde(default)]
    pub metric_display: Option<MetricDisplayConfig>,
    #[serde(default)]
    pub branches: IndexMap<String, String>, // branch_name -> version_id (严格保持分支创建先后时序)
    #[serde(default)]
    pub tags: IndexMap<String, String>, // tag_name -> version_id (严格保持标签打标先后时序)
    #[serde(default, serialize_with = "serialize_sorted_versions")]
    pub versions: HashMap<String, VersionMeta>, // version_id -> VersionMeta (按 v1..vN 自然数字大小升序)
}

fn default_branch() -> String {
    "main".to_string()
}

fn default_next_id() -> u64 {
    1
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
    sorted_entries.sort_by(|(a_id, _), (b_id, _)| {
        let num_a = a_id
            .strip_prefix('v')
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(u64::MAX);
        let num_b = b_id
            .strip_prefix('v')
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(u64::MAX);
        if num_a != num_b {
            num_a.cmp(&num_b)
        } else {
            a_id.cmp(b_id)
        }
    });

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
        // 旧格式无 match_key / profiles，反序列化应向后兼容且序列化省略空字段
        let legacy_yaml = r#"
source_file: artifacts/metrics.yaml
fields:
  - key: sharpe
    label: Sharpe
"#;
        let legacy: MetricDisplayConfig = serde_yaml::from_str(legacy_yaml).unwrap();
        assert_eq!(legacy.match_key, None);
        assert_eq!(legacy.profiles, None);
        let serialized_legacy = serde_yaml::to_string(&legacy).unwrap();
        assert!(!serialized_legacy.contains("match_key"));
        assert!(!serialized_legacy.contains("profiles"));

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
      format: number
  beta:
    - key: stats.rate
      label: Rate
      format: percent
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
    }
}

