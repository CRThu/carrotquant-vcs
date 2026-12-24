// 发布模式下使用 Windows GUI 子系统，双击启动零黑框、无需 FreeConsole()
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::net::SocketAddr;
use std::sync::Arc;

#[cfg(not(debug_assertions))]
use tauri::WebviewUrl;
use tauri::WebviewWindowBuilder;

use carrotquant_vcs_lib::WorkspaceManager;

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
    let preferred_port = carrotquant_vcs_lib::DEFAULT_SERVER_PORT;
    let preferred_addr = SocketAddr::from(([127, 0, 0, 1], preferred_port));
    // 先同步绑定端口；调试模式下端口冲突时提示 VCS_BACKEND_PORT 对齐 Vite 代理
    let std_listener = std::net::TcpListener::bind(preferred_addr)
        .or_else(|e| {
            #[cfg(debug_assertions)]
            eprintln!(
                "警告: 开发端口 {} 已被占用 ({})，回退随机端口后请用 VCS_BACKEND_PORT=<实际端口> 对齐 Vite 代理",
                preferred_port, e
            );
            #[cfg(not(debug_assertions))]
            eprintln!("警告: 端口 {} 已被占用 ({})，回退至系统随机空闲端口", preferred_port, e);
            std::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        })
        .expect("Failed to bind local loopback port for embedded REST server");
    std_listener
        .set_nonblocking(true)
        .expect("Failed to set listener non-blocking");
    let port = std_listener
        .local_addr()
        .expect("Failed to read bound port")
        .port();

    let token =
        carrotquant_vcs_lib::generate_api_token().expect("Failed to generate session API token");

    let ws_mgr_setup = Arc::clone(&ws_mgr);
    let token_setup = token.clone();
    tauri::Builder::default()
        .manage(GuiApiConfig { port, token })
        .invoke_handler(tauri::generate_handler![get_api_config])
        .setup(move |app| {
            let ws_mgr_clone = Arc::clone(&ws_mgr_setup);
            let token_clone = token_setup.clone();
            tauri::async_runtime::spawn(async move {
                let listener = match tokio::net::TcpListener::from_std(std_listener) {
                    Ok(l) => l,
                    Err(e) => {
                        eprintln!("Failed to adopt TcpListener in Tokio runtime: {}", e);
                        return;
                    }
                };
                if let Err(e) =
                    carrotquant_vcs_lib::serve_with_listener(ws_mgr_clone, listener, Some(token_clone)).await
                {
                    eprintln!("Failed to start embedded server: {}", e);
                }
            });

            // 复用 tauri.conf.json 窗口配置；生产构建直接指向同源内嵌服务并携带启动 Token（前端立即剥离并换取只读 Cookie）
            let mut win_cfg = app.config().app.windows[0].clone();
            win_cfg.create = true;
            #[cfg(not(debug_assertions))]
            {
                let url = format!("http://127.0.0.1:{}/?token={}", port, token_setup);
                win_cfg.url = WebviewUrl::External(url.parse()?);
            }
            WebviewWindowBuilder::from_config(app.handle(), &win_cfg)?.build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
