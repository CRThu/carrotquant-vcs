use serde::{Deserialize, Serialize};

/// 严格从逻辑版本 ID 提取数字（仅识别 `v{N}`，如 `"v4"` -> `Some(4)`；不对物理目录名做隐式猜测）
pub fn extract_version_number(version_id: &str) -> Option<u64> {
    let digits = version_id.strip_prefix('v')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u64>().ok()
}

/// 策略版本元数据（记录在 cqvcs.yaml 中）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VersionMeta {
    #[serde(default)]
    pub name: String, // 物理文件夹名称 (如 "sma_cross_baseline")
    #[serde(default)]
    pub parents: Vec<String>,
    pub branch: String,
    pub title: String,
    pub created_at: String,
    #[serde(default)]
    pub summary: String,
}

/// 策略版本完整详情（聚合物理锁状态、活跃状态与回测指标）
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
pub struct CreateVersionRequest {
    pub name: String,
    pub branch: String,
    pub parent: Option<String>,
    #[serde(default)]
    pub is_empty: bool,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub summary: String,
}

/// 多父合并演进请求 (Merge Wizard)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MergeVersionRequest {
    pub name: String,
    pub branch: String,
    pub parents: Vec<String>,
    pub seed_parent: Option<String>, // 作为物理底子拷贝的父版本 ID（为 None 时默认克隆 parents[0]）
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub summary: String,
}

/// 更新版本元数据请求 (PATCH /api/v1/versions/:id)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateVersionRequest {
    pub name: Option<String>,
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
