use axum::{
    routing::{delete, get, patch, post, put},
    Router,
};
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;

use super::handlers::*;

/// 构建全量 Axum RESTful API 路由树
pub fn create_router(app_state: Arc<AppState>) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        // 0. 系统健康检测
        .route("/api/v1/health", get(health_check))
        // 1. 工作区与拓扑资源
        .route("/api/v1/workspace", get(get_workspace_overview).put(open_workspace))
        .route("/api/v1/workspace/close", post(close_workspace))
        .route("/api/v1/workspace/reindex", post(reindex_workspace))
        .route(
            "/api/v1/workspace/recent",
            get(get_recent_workspaces).delete(delete_recent_workspaces),
        )
        // 2. 分支指针资源
        .route("/api/v1/branches", get(get_branches))
        .route("/api/v1/branches", post(create_branch))
        .route("/api/v1/branches/{name}", patch(rename_branch))
        .route("/api/v1/branches/{name}", delete(delete_branch))
        // 3. 策略版本生命周期
        .route("/api/v1/versions", get(list_versions))
        .route("/api/v1/versions", post(create_version))
        .route("/api/v1/versions/merge", post(merge_versions))
        .route("/api/v1/versions/{id}", get(get_version))
        .route("/api/v1/versions/{id}", patch(update_version_meta))
        .route("/api/v1/versions/{id}", delete(delete_version))
        .route("/api/v1/versions/{id}/activate", post(activate_version))
        // 4. 业务标签管理
        .route("/api/v1/tags", get(get_tags))
        .route("/api/v1/tags", post(set_tag))
        .route("/api/v1/tags/{name}", delete(delete_tag))
        // 5. 差异比对资源
        .route("/api/v1/diff", get(get_diff))
        // 6. 物理文件与流式直出
        .route("/api/v1/versions/{id}/files", get(get_version_files))
        .route("/api/v1/versions/{id}/files/content", get(get_version_file_content))
        .route("/api/v1/versions/{id}/files/raw", get(stream_version_file_raw))
        // 7. 极简物理锁定资源
        .route("/api/v1/versions/{id}/lock", post(lock_version_endpoint))
        .route("/api/v1/versions/{id}/lock", delete(unlock_version_endpoint))
        .route("/api/v1/locks", delete(clear_all_locks_endpoint))
        // 8. 安全回收站资源
        .route("/api/v1/trash", get(list_trash_endpoint))
        .route("/api/v1/trash/{id}/restore", post(restore_trash_endpoint))
        .route("/api/v1/trash", delete(purge_trash_endpoint))
        // 9. 灾备归档资源
        .route("/api/v1/backups", get(list_backups_endpoint))
        .route("/api/v1/backups", post(create_backup_endpoint))
        .route("/api/v1/backups/{filename}/restore", post(restore_backup_endpoint))
        // 10. 设置与配置资源
        .route("/api/v1/config", get(get_global_config_endpoint))
        .route("/api/v1/config", put(update_global_config_endpoint))
        .route("/api/v1/workspace/config", get(get_workspace_config_endpoint))
        .route("/api/v1/workspace/config", patch(update_workspace_config_endpoint))
        // 11. 外部环境联动与目录浏览
        .route("/api/v1/system/open", post(open_system_target_endpoint))
        .route("/api/v1/system/browse-dirs", get(browse_directories_endpoint))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(app_state)
}
