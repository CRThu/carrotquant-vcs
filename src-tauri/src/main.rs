use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{CommandFactory, Parser};

use carrotquant_vcs_lib::cli::{execute_cli_subcommand, Cli, Commands};
use carrotquant_vcs_lib::{start_server, WorkspaceManager};

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let Some(cmd) = cli.command.clone() else {
        let _ = Cli::command().print_help();
        println!();
        return ExitCode::SUCCESS;
    };

    match cmd {
        Commands::Server { bind, token } => {
            let _ = tracing_subscriber::fmt::try_init();

            let ws_mgr = Arc::new(WorkspaceManager::new());
            let global_cfg = match WorkspaceManager::load_global_config() {
                Ok(cfg) => cfg,
                Err(e) => {
                    eprintln!("警告: 读取全局配置失败，回退默认配置: {}", e);
                    Default::default()
                }
            };
            let listen_addr =
                bind.unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], global_cfg.server_port)));
            let effective_token = token
                .or_else(|| std::env::var("CQVCS_API_TOKEN").ok())
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty());

            println!("CarrotQuant VCS REST Server listening on http://{}", listen_addr);
            if effective_token.is_some() {
                println!("API Token auth: enabled (Bearer / ?token=)");
            } else if !listen_addr.ip().is_loopback() {
                eprintln!(
                    "警告: 当前绑定非回环地址 ({}) 且未配置 --token / CQVCS_API_TOKEN，接口处于无鉴权暴露状态！",
                    listen_addr
                );
            } else {
                eprintln!(
                    "警告: 未配置 --token / CQVCS_API_TOKEN，当前处于无鉴权模式，请仅在可信本机/内网使用。"
                );
            }

            if let Err(e) = start_server(ws_mgr, listen_addr, effective_token).await {
                eprintln!("Server error: {}", e);
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }

        other_cmd => execute_cli_subcommand(&cli, &other_cmd),
    }
}
