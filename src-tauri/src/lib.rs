pub mod api;
pub mod cli;
pub mod core;
pub mod errors;
pub mod models;

use std::sync::Arc;
use tracing::info;

pub use api::{create_router, serve_embedded_webui, AppState};
pub use core::workspace::WorkspaceManager;

/// 默认服务监听端口（Server 与桌面端共用单一事实来源）
pub const DEFAULT_SERVER_PORT: u16 = 28888;

/// 构建完整同源服务路由（`/api/v1/*` 鉴权受控 + 其余路径回退内嵌 Web UI，供 Server 与 GUI 复用）
pub fn create_app_router(app_state: Arc<AppState>) -> axum::Router {
    axum::Router::new()
        .fallback(serve_embedded_webui)
        .merge(create_router(app_state))
}

/// 使用操作系统 CSPRNG 生成 256-bit 随机 API Token（64 位小写十六进制）
pub fn generate_api_token() -> Result<String, getrandom::Error> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)?;
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{:02x}", b);
    }
    Ok(out)
}

/// 归一化 API Token（去除首尾空白，空串视为未设置，供 main 与 lib 共享）
pub fn normalize_token(raw: Option<String>) -> Option<String> {
    raw.map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
}

/// 基于已绑定 TcpListener 启动 Axum RESTful 后端服务（供 GUI 同步探测端口后复用）
pub async fn serve_with_listener(
    ws_mgr: Arc<WorkspaceManager>,
    listener: tokio::net::TcpListener,
    api_token: Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let local_addr = listener.local_addr()?;
    let normalized_token = normalize_token(api_token);

    let app_state = Arc::new(AppState {
        ws_mgr,
        api_token: normalized_token,
    });
    let app = create_app_router(app_state);

    info!("CarrotQuant VCS REST Server listening on http://{}", local_addr);

    axum::serve(listener, app).await?;
    Ok(())
}
