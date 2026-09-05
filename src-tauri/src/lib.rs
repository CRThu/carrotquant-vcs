pub mod api;
pub mod cli;
pub mod core;
pub mod errors;
pub mod models;

use std::sync::Arc;
use std::net::SocketAddr;
use tracing::info;

pub use api::{create_router, AppState};
pub use core::workspace::WorkspaceManager;

/// 启动 Axum RESTful 后端服务
pub async fn start_server(
    ws_mgr: Arc<WorkspaceManager>,
    port: u16,
) -> Result<(), Box<dyn std::error::Error>> {
    let app_state = Arc::new(AppState { ws_mgr });
    let app = create_router(app_state);

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    info!("CarrotQuant VCS REST Server listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
