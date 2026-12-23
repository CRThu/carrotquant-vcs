// 发布模式下使用 Windows GUI 子系统，双击启动零黑框、无需 FreeConsole()
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::net::SocketAddr;
use std::sync::Arc;

use carrotquant_vcs_lib::{start_server, WorkspaceManager};

#[derive(Clone, serde::Serialize)]
struct GuiApiConfig {
    port: u16,
    token: String,
}

#[tauri::command]
fn get_api_config(cfg: tauri::State<'_, GuiApiConfig>) -> GuiApiConfig {
    cfg.inner().clone()
}

fn main() {
    let _ = tracing_subscriber::fmt::try_init();

    let ws_mgr = Arc::new(WorkspaceManager::new());
    let global_cfg = match WorkspaceManager::load_global_config() {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("警告: 读取全局配置失败，回退默认配置: {}", e);
            Default::default()
        }
    };
    let port = global_cfg.server_port;
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let token =
        carrotquant_vcs_lib::generate_api_token().expect("Failed to generate session API token");

    // 后台异步启动带会话随机 Token 保护的本地 Axum REST 服务（固定绑定回环地址）
    let ws_mgr_clone = Arc::clone(&ws_mgr);
    let token_clone = token.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = start_server(ws_mgr_clone, addr, Some(token_clone)).await {
            eprintln!("Failed to start Axum REST server: {}", e);
        }
    });

    tauri::Builder::default()
        .manage(GuiApiConfig { port, token })
        .invoke_handler(tauri::generate_handler![get_api_config])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
