use serde::{Deserialize, Serialize};

/// 变动文件状态枚举
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum FileChangeStatus {
    Added,
    Deleted,
    Modified,
    Unchanged,
}

/// 差异比对文件简要信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangedFileInfo {
    pub path: String,
    pub status: FileChangeStatus,
    pub is_binary: bool,
    pub base_size: u64,
    pub target_size: u64,
}

/// Monaco Diff 详细内容
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileDiffDetail {
    pub path: String,
    pub base_content: String,
    pub target_content: String,
    pub language: String,
    pub is_binary: bool,
}

/// 差异比对响应 (GET /api/v1/diff?base=...&target=...&path=...)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffResponse {
    pub base_version: String,
    pub target_version: String,
    pub changed_files: Vec<ChangedFileInfo>,
    pub file_diff: Option<FileDiffDetail>,
}
