use serde::{Deserialize, Serialize};
use super::version::VersionMeta;

/// 回收站中的暂存策略项
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrashItem {
    pub version_id: String,
    pub deleted_at: String,
    pub original_meta: Option<VersionMeta>,
}

/// 回收站列表响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrashListResponse {
    pub items: Vec<TrashItem>,
}
