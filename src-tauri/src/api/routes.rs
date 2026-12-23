use axum::{
    extract::{Request, State},
    http::{header, Method},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post, put},
    Router,
};
use std::sync::Arc;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

use crate::errors::VcsError;
use super::handlers::*;
use super::system::browse_directories_endpoint;

/// 常量时间字节比对，防御基于耗时的 Token 探测
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b.iter()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// 统一提取 API Token：兼容标准 Authorization: Bearer 与 URL Query ?token=
fn extract_token(req: &Request) -> Option<String> {
    if let Some(auth_val) = req.headers().get(header::AUTHORIZATION) {
        if let Ok(auth_str) = auth_val.to_str() {
            let trimmed = auth_str.trim();
            if trimmed.len() > 7 && trimmed[..7].eq_ignore_ascii_case("bearer ") {
                let tok = trimmed[7..].trim();
                if !tok.is_empty() {
                    return Some(tok.to_string());
                }
            }
        }
    }

    if let Some(query) = req.uri().query() {
        for pair in query.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                if k == "token" && !v.is_empty() {
                    return Some(v.to_string());
                }
            }
        }
    }

    None
}

/// 可选 API Token 鉴权中间件（未配置 token 时全放行；健康检查与 CORS 预检免鉴权）
async fn require_api_token(
    State(state): State<Arc<AppState>>,
    req: Request,
    next: Next,
) -> Response {
    let Some(expected) = state.api_token.as_deref() else {
        return next.run(req).await;
    };

    if req.method() == Method::OPTIONS || req.uri().path() == "/api/v1/health" {
        return next.run(req).await;
    }

    match extract_token(&req) {
        Some(provided) if constant_time_eq(provided.as_bytes(), expected.as_bytes()) => {
            next.run(req).await
        }
        _ => VcsError::Unauthorized("缺少或无效的 API Token".to_string()).into_response(),
    }
}

/// 构建全量 Axum RESTful API 路由树
pub fn create_router(app_state: Arc<AppState>) -> Router {
    let cors = CorsLayer::permissive();

    // TraceLayer 仅记录 method 与 path，严禁记录 query string 以免泄露 ?token=
    let trace = TraceLayer::new_for_http().make_span_with(|req: &Request| {
        tracing::info_span!(
            "http_request",
            method = %req.method(),
            path = %req.uri().path()
        )
    });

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
        // 9. 设置与配置资源
        .route("/api/v1/config", get(get_global_config_endpoint))
        .route("/api/v1/config", put(update_global_config_endpoint))
        .route("/api/v1/workspace/config", get(get_workspace_config_endpoint))
        .route("/api/v1/workspace/config", patch(update_workspace_config_endpoint))
        // 11. 本地目录浏览（仅用于打开工作区选择器）
        .route("/api/v1/system/browse-dirs", get(browse_directories_endpoint))
        .layer(middleware::from_fn_with_state(app_state.clone(), require_api_token))
        .layer(cors)
        .layer(trace)
        .with_state(app_state)
}
