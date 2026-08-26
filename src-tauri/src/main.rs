// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;
use carrotquant_vcs_lib::{start_server, WorkspaceManager};

#[tokio::main]
async fn main() {
    let _ = tracing_subscriber::fmt::try_init();

    let ws_mgr = Arc::new(WorkspaceManager::new());
    let global_cfg = WorkspaceManager::load_global_config().unwrap_or_default();
    let port = global_cfg.server_port;

    let args: Vec<String> = std::env::args().collect();
    let server_only = args.iter().any(|arg| arg == "--server-only");

    if server_only {
        println!("CarrotQuant VCS REST Server listening on http://127.0.0.1:{}", port);
        if let Err(e) = start_server(ws_mgr, port).await {
            eprintln!("Server error: {}", e);
        }
        return;
    }

    // 后台启动 Axum REST 服务器供桌面端及外部工具直连
    let ws_mgr_clone = Arc::clone(&ws_mgr);
    tokio::spawn(async move {
        if let Err(e) = start_server(ws_mgr_clone, port).await {
            eprintln!("Failed to start Axum REST server: {}", e);
        }
    });

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
