use serde::{Deserialize, Serialize};

/// 灾备归档包元数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupItem {
    pub filename: String,
    pub created_at: String,
    pub size_bytes: u64,
    pub note: Option<String>,
}

/// 灾备归档列表响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupListResponse {
    pub backups: Vec<BackupItem>,
}

/// 创建备份请求 (POST /api/v1/backups)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateBackupRequest {
    pub note: Option<String>,
}
