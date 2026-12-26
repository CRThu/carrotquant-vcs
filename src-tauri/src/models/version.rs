use serde::{Deserialize, Serialize};

/// 严格从逻辑版本 ID 提取数字（仅识别 `v{N}`，如 `"v4"` -> `Some(4)`；不对物理目录名做隐式猜测）
pub fn extract_version_number(version_id: &str) -> Option<u64> {
    let digits = version_id.strip_prefix('v')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u64>().ok()
}

/// 版本元数据（记录在 cqvcs.yaml 中）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VersionMeta {
    #[serde(default)]
    pub dir: String, // 物理文件夹名称 (如 "sma_cross_baseline")
    #[serde(default)]
    pub parents: Vec<String>,
    pub branch: String,
    pub title: String,
    pub created_at: String,
    #[serde(default)]
    pub summary: String,
}

/// 版本完整详情（聚合软锁状态、活跃状态与指标）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionDetail {
    pub id: String,
    pub meta: VersionMeta,
    pub is_locked: bool,
    pub is_active: bool,
    pub tags: Vec<String>,
    pub metrics: Option<serde_json::Value>,
}

/// 单父派生/新建版本请求 (2x2 操作矩阵)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateVersionRequest {
    pub dir: String,
    pub branch: String,
    pub parent: Option<String>,
    #[serde(default)]
    pub is_empty: bool,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub summary: String,
}

/// 多父合并演进请求（记录多父血统，不做自动文本合并）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MergeVersionRequest {
    pub dir: String,
    pub branch: String,
    pub parents: Vec<String>,
    pub base_parent: Option<String>, // 作为目录底本克隆的父版本 ID（为 None 时默认克隆 parents[0]）
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub summary: String,
}

/// 更新版本元数据或重命名目录请求 (PATCH /api/v1/versions/:id)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateVersionRequest {
    pub dir: Option<String>,
    pub branch: Option<String>,
    pub parents: Option<Vec<String>>,
    pub title: Option<String>,
    pub summary: Option<String>,
}

/// 物理文件描述条目
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileNode {
    pub path: String,
    pub size: u64,
    pub is_binary: bool,
}

/// 文件树响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionFilesResponse {
    pub files: Vec<FileNode>,
}

/// 单个文本文件内容响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileContentResponse {
    pub path: String,
    pub content: String,
    pub mime_type: String,
}
