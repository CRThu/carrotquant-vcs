use std::process::ExitCode;
use std::sync::Arc;
use clap::Parser;

use carrotquant_vcs_lib::cli::{execute_cli_subcommand, Cli, Commands};
use carrotquant_vcs_lib::{start_server, WorkspaceManager};

#[cfg(windows)]
extern "system" {
    fn FreeConsole() -> i32;
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let cmd = cli.command.clone().unwrap_or(Commands::Gui);

    match cmd {
        Commands::Gui => {
            #[cfg(windows)]
            unsafe {
                // 若是从资源管理器双击拉起，极速脱离临时控制台，实现纯净无黑框呈现
                FreeConsole();
            }

            let _ = tracing_subscriber::fmt::try_init();

            let ws_mgr = Arc::new(WorkspaceManager::new());
            let global_cfg = WorkspaceManager::load_global_config().unwrap_or_default();
            let port = global_cfg.server_port;

            // 后台异步启动 Axum REST 服务器供桌面端及外部工具直连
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

            ExitCode::SUCCESS
        }

        Commands::Server { port } => {
            let _ = tracing_subscriber::fmt::try_init();

            let ws_mgr = Arc::new(WorkspaceManager::new());
            let global_cfg = WorkspaceManager::load_global_config().unwrap_or_default();
            let listen_port = port.unwrap_or(global_cfg.server_port);

            println!("CarrotQuant VCS REST Server listening on http://127.0.0.1:{}", listen_port);
            if let Err(e) = start_server(ws_mgr, listen_port).await {
                eprintln!("Server error: {}", e);
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }

        other_cmd => {
            execute_cli_subcommand(&cli, &other_cmd)
        }
    }
}
