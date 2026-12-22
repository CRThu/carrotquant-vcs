use std::process::ExitCode;
use std::sync::Arc;
#[cfg(not(feature = "gui"))]
use clap::CommandFactory;
use clap::Parser;

use carrotquant_vcs_lib::cli::{execute_cli_subcommand, Cli, Commands};
use carrotquant_vcs_lib::{start_server, WorkspaceManager};

#[cfg(all(windows, feature = "gui"))]
extern "system" {
    fn FreeConsole() -> i32;
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let Some(cmd) = cli.command.clone() else {
        #[cfg(feature = "gui")]
        {
            return launch_gui().await;
        }
        #[cfg(not(feature = "gui"))]
        {
            let _ = Cli::command().print_help();
            println!();
            return ExitCode::SUCCESS;
        }
    };

    match cmd {
        Commands::Gui => {
            #[cfg(feature = "gui")]
            {
                launch_gui().await
            }
            #[cfg(not(feature = "gui"))]
            {
                eprintln!("当前构建未启用 gui feature；请使用默认全量版 (`cargo build`) 或改用 `cqvcs server` / CLI 子命令。");
                ExitCode::from(1)
            }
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

#[cfg(feature = "gui")]
async fn launch_gui() -> ExitCode {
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
