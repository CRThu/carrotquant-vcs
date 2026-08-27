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
    pub branches: HashMap<String, String>, // branch_name -> version_id
    #[serde(default)]
    pub tags: HashMap<String, String>, // tag_name -> version_id
    #[serde(default)]
    pub versions: HashMap<String, VersionMeta>, // version_id -> VersionMeta
}

fn default_branch() -> String {
    "main".to_string()
}

fn default_next_id() -> u64 {
    1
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

