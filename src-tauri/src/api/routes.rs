use axum::{
    extract::{Extension, Request},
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

/// HttpOnly 只读预览 Cookie 名称（仅用于 GET/HEAD /versions/{id}/files/raw，浏览器原生 <img>/<iframe> 自动携带）
pub const SESSION_COOKIE_NAME: &str = "cqvcs_session";

/// 独立随机预览会话密钥（与主 API Token 物理隔离，仅在启用 api_token 时于路由初始化阶段生成）
#[derive(Clone)]
pub struct PreviewSecret(pub Option<String>);

#[derive(Clone)]
struct AuthContext {
    api_token: Option<String>,
    preview_secret: Option<String>,
}

/// 判断请求路径是否严格匹配 /api/v1/versions/{id}/files/raw
fn is_raw_file_path(path: &str) -> bool {
    path.strip_prefix("/api/v1/versions/")
        .and_then(|rest| rest.strip_suffix("/files/raw"))
        .is_some_and(|id| !id.is_empty() && !id.contains('/'))
}

/// 常量时间字节比对，防御基于耗时的 Token 探测
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b.iter()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// 校验只读预览 Cookie 请求严格来自同源（拦截 RFC 6265bis 下 127.0.0.1 跨端口携带 Cookie）
fn is_same_origin_preview(req: &Request) -> bool {
    if let Some(sfs) = req.headers().get("sec-fetch-site").and_then(|v| v.to_str().ok()) {
        let sfs = sfs.trim().to_ascii_lowercase();
        if sfs != "same-origin" && sfs != "none" {
            return false;
        }
    }
    if let Some(origin) = req.headers().get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        let origin_host = origin
            .split_once("://")
            .map(|(_, rest)| rest.trim_end_matches('/'));
        let req_host = req.headers().get(header::HOST).and_then(|v| v.to_str().ok());
        if let (Some(oh), Some(rh)) = (origin_host, req_host) {
            if !oh.eq_ignore_ascii_case(rh.trim()) {
                return false;
            }
        } else {
            return false;
        }
    }
    true
}

/// 校验 API Token：
/// - Authorization: Bearer <TOKEN> 拥有全量接口访问权限；
/// - cqvcs_session Cookie 仅允许同源 GET/HEAD 访问 /api/v1/versions/{id}/files/raw，且校验独立随机预览密钥。
fn is_request_authorized(req: &Request, expected_token: &str, preview_secret: Option<&str>) -> bool {
    if let Some(auth_val) = req.headers().get(header::AUTHORIZATION) {
        if let Ok(auth_str) = auth_val.to_str() {
            let trimmed = auth_str.trim();
            if trimmed.len() > 7 && trimmed[..7].eq_ignore_ascii_case("bearer ") {
                let tok = trimmed[7..].trim();
                if !tok.is_empty() && constant_time_eq(tok.as_bytes(), expected_token.as_bytes()) {
                    return true;
                }
            }
        }
    }

    let is_preview_req =
        (req.method() == Method::GET || req.method() == Method::HEAD)
            && is_raw_file_path(req.uri().path())
            && is_same_origin_preview(req);
    if is_preview_req {
        if let Some(expected_secret) = preview_secret {
            if let Some(cookie_hdr) = req.headers().get(header::COOKIE) {
                if let Ok(cookie_str) = cookie_hdr.to_str() {
                    for pair in cookie_str.split(';') {
                        if let Some((k, v)) = pair.trim().split_once('=') {
                            if k.trim() == SESSION_COOKIE_NAME
                                && constant_time_eq(v.trim().as_bytes(), expected_secret.as_bytes())
                            {
                                return true;
                            }
                        }
                    }
                }
            }
        }
    }

    false
}

/// 可选 API Token 鉴权中间件（未配置 token 时全放行；健康检查与 CORS 预检免鉴权）
async fn require_api_token(
    axum::extract::State(auth): axum::extract::State<Arc<AuthContext>>,
    req: Request,
    next: Next,
) -> Response {
    let Some(expected) = auth.api_token.as_deref() else {
        return next.run(req).await;
    };

    if req.method() == Method::OPTIONS || req.uri().path() == "/api/v1/health" {
        return next.run(req).await;
    }

    if is_request_authorized(&req, expected, auth.preview_secret.as_deref()) {
        next.run(req).await
    } else {
        VcsError::Unauthorized("缺少或无效的 API Token".to_string()).into_response()
    }
}

/// 构建全量 Axum RESTful API 路由树（跨域由 Token / --insecure 控制）
pub fn create_router(app_state: Arc<AppState>) -> Router {
    let cors = CorsLayer::permissive();
    let preview_secret = PreviewSecret(
        app_state
            .api_token
            .as_ref()
            .map(|_| crate::generate_api_token().expect("OS CSPRNG 生成预览会话密钥失败")),
    );
    let auth_ctx = Arc::new(AuthContext {
        api_token: app_state.api_token.clone(),
        preview_secret: preview_secret.0.clone(),
    });

    // TraceLayer 仅记录 method 与 path
    let trace = TraceLayer::new_for_http().make_span_with(|req: &Request| {
        tracing::info_span!(
            "http_request",
            method = %req.method(),
            path = %req.uri().path()
        )
    });

    Router::new()
        // 0. 系统健康检测与会话 Cookie 签发
        .route("/api/v1/health", get(health_check))
        .route("/api/v1/session", post(create_session))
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
        .route("/api/v1/versions/random-name", get(get_random_version_name))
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
        // 10. 本地目录浏览（仅用于打开工作区选择器）
        .route("/api/v1/system/browse-dirs", get(browse_directories_endpoint))
        .layer(middleware::from_fn_with_state(auth_ctx, require_api_token))
        .layer(Extension(preview_secret))
        .layer(cors)
        .layer(trace)
        .with_state(app_state)
}
