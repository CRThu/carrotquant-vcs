pub mod api;
pub mod cli;
pub mod core;
pub mod errors;
pub mod models;

use std::net::SocketAddr;
use std::sync::Arc;
use tracing::info;

pub use api::{create_router, AppState};
pub use core::workspace::WorkspaceManager;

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

/// 启动 Axum RESTful 后端服务
pub async fn start_server(
    ws_mgr: Arc<WorkspaceManager>,
    addr: SocketAddr,
    api_token: Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let normalized_token = api_token
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());

    let app_state = Arc::new(AppState {
        ws_mgr,
        api_token: normalized_token,
    });
    let app = create_router(app_state);

    info!("CarrotQuant VCS REST Server listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
