// 发布模式下使用 Windows GUI 子系统，双击启动零黑框、无需 FreeConsole()
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::net::SocketAddr;
use std::sync::Arc;

#[cfg(not(debug_assertions))]
use axum::{
    body::Body,
    extract::{Request, State},
    http::{header, StatusCode},
    response::Response,
    Router,
};
#[cfg(not(debug_assertions))]
use tauri::WebviewUrl;
use tauri::WebviewWindowBuilder;

use carrotquant_vcs_lib::{WorkspaceManager};

#[derive(Clone, serde::Serialize)]
struct GuiApiConfig {
    port: u16,
    token: String,
}

#[tauri::command]
fn get_api_config(cfg: tauri::State<'_, GuiApiConfig>) -> GuiApiConfig {
    cfg.inner().clone()
}

/// 在生产桌面构建下由内嵌 Axum 同源托管 Tauri 打包产物（消除 tauri.localhost <-> 127.0.0.1 跨源 Cookie 问题）
#[cfg(not(debug_assertions))]
async fn serve_embedded_asset(
    State(app_handle): State<tauri::AppHandle>,
    req: Request,
) -> Response {
    let raw_path = req.uri().path();
    if raw_path == "/api" || raw_path.starts_with("/api/") {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::empty())
            .unwrap();
    }

    let normalized = if raw_path == "/" || raw_path.is_empty() {
        "/index.html".to_string()
    } else if raw_path.starts_with('/') {
        raw_path.to_string()
    } else {
        format!("/{}", raw_path)
    };

    let resolver = app_handle.asset_resolver();
    let asset = resolver.get(normalized.clone()).or_else(|| {
        let leaf = normalized.rsplit('/').next().unwrap_or("");
        if !leaf.contains('.') {
            resolver.get("/index.html".to_string())
        } else {
            None
        }
    });

    match asset {
        Some(asset) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, asset.mime_type)
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(header::REFERRER_POLICY, "no-referrer")
            .body(Body::from(asset.bytes))
            .unwrap(),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::empty())
            .unwrap(),
    }
}

fn main() {
    let _ = tracing_subscriber::fmt::try_init();

    let ws_mgr = Arc::new(WorkspaceManager::new());
    let global_cfg = WorkspaceManager::load_global_config_or_default();
    let preferred_port = global_cfg.server_port;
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
            #[cfg(debug_assertions)]
            {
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
                        eprintln!("Failed to start Axum REST server: {}", e);
                    }
                });
            }

            #[cfg(not(debug_assertions))]
            {
                let app_handle = app.handle().clone();
                let app_state = Arc::new(carrotquant_vcs_lib::AppState {
                    ws_mgr: Arc::clone(&ws_mgr_setup),
                    api_token: Some(token_setup.clone()),
                });
                let api_router = carrotquant_vcs_lib::create_router(app_state);
                let gui_router = Router::new()
                    .fallback(serve_embedded_asset)
                    .with_state(app_handle)
                    .merge(api_router);

                tauri::async_runtime::spawn(async move {
                    let listener = match tokio::net::TcpListener::from_std(std_listener) {
                        Ok(l) => l,
                        Err(e) => {
                            eprintln!("Failed to adopt TcpListener in Tokio runtime: {}", e);
                            return;
                        }
                    };
                    if let Err(e) = axum::serve(listener, gui_router).await {
                        eprintln!("Failed to start embedded GUI server: {}", e);
                    }
                });
            }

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
