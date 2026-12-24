use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{CommandFactory, Parser};

use carrotquant_vcs_lib::cli::{execute_cli_subcommand, Cli, Commands};
use carrotquant_vcs_lib::{
    normalize_token, serve_with_listener, WorkspaceManager, DEFAULT_SERVER_PORT,
};

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let Some(cmd) = cli.command.clone() else {
        let _ = Cli::command().print_help();
        println!();
        return ExitCode::SUCCESS;
    };

    match cmd {
        Commands::Server { bind, token, insecure } => {
            let _ = tracing_subscriber::fmt::try_init();

            let ws_mgr = Arc::new(WorkspaceManager::new());
            let listen_addr =
                bind.unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], DEFAULT_SERVER_PORT)));

            // 显式传入空白 --token "" 时拒绝静默覆盖环境变量或关闭鉴权
            let effective_token = if let Some(raw_token) = token {
                match normalize_token(Some(raw_token)) {
                    Some(t) => Some(t),
                    None => {
                        eprintln!("错误: --token 参数不能为空白字符串。");
                        return ExitCode::from(2);
                    }
                }
            } else {
                normalize_token(std::env::var("CQVCS_API_TOKEN").ok())
            };

            if effective_token.is_none() && !insecure {
                eprintln!(
                    "错误: 未配置 --token / CQVCS_API_TOKEN，拒绝无鉴权启动服务 ({})。请配置 --token / CQVCS_API_TOKEN，或仅在可信环境显式传 --insecure 放行。",
                    listen_addr
                );
                return ExitCode::from(2);
            }

            // 先绑定端口再输出实际监听地址（避免端口冲突或 :0 时谎报地址）
            let listener = match tokio::net::TcpListener::bind(listen_addr).await {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("Server error: 绑定监听地址 {} 失败: {}", listen_addr, e);
                    return ExitCode::from(1);
                }
            };
            let actual_addr = listener.local_addr().unwrap_or(listen_addr);

            println!("CarrotQuant VCS Server listening on http://{}", actual_addr);
            if effective_token.is_some() {
                println!("Web UI & API Token auth: enabled (browser: http://{}/?token=<TOKEN>)", actual_addr);
            } else {
                println!("Web UI: http://{}/", actual_addr);
                eprintln!(
                    "警告: 已通过 --insecure 启用无鉴权模式 ({})，请仅限可信环境使用！",
                    actual_addr
                );
            }

            if let Err(e) = serve_with_listener(ws_mgr, listener, effective_token).await {
                eprintln!("Server error: {}", e);
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }

        other_cmd => execute_cli_subcommand(&cli, &other_cmd),
    }
}
