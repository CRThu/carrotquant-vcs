use std::path::{Path, PathBuf};
use std::process::ExitCode;
use clap::{Parser, Subcommand};
use serde_json::json;

use crate::core::backup_engine::BackupEngine;
use crate::core::branch_service::BranchService;
use crate::core::dag_engine::DagEngine;
use crate::core::diff_engine::DiffEngine;
use crate::core::index_manager::IndexManager;
use crate::core::lock_manager;
use crate::core::version_service::{
    CreateVersionArgs, MergeVersionsArgs, VersionService,
};
use crate::core::workspace::WorkspaceManager;
use crate::errors::VcsError;

#[derive(Parser, Debug, Clone)]
#[command(
    name = "cqvcs",
    about = "CarrotQuant VCS - 物理平铺式量化策略版本控制系统",
    version = env!("CARGO_PKG_VERSION"),
    propagate_version = true
)]
pub struct Cli {
    #[arg(short = 'C', long, global = true, help = "指定策略工作区根目录路径 (默认自动逐级向上追溯)")]
    pub workspace: Option<PathBuf>,

    #[arg(long, global = true, help = "以标准 JSON 格式输出结果")]
    pub json: bool,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug, Clone, PartialEq)]
pub enum Commands {
    /// 启动桌面图形界面 (默认推荐)
    Gui,

    /// 启动独立 Axum REST API 控制台后端服务
    Server {
        #[arg(short, long, help = "监听端口 (默认使用配置文件或 28888)")]
        port: Option<u16>,
    },

    /// 初始化新的策略工作区
    Init {
        #[arg(help = "目标目录路径 (默认当前目录)")]
        path: Option<PathBuf>,

        #[arg(short, long, help = "工作区名称 (默认采用目标文件夹名称)")]
        name: Option<String>,
    },

    /// 查看当前工作区状态、HEAD版本与分支概况
    Status,

    /// 查看指定版本或当前版本的详细信息与回测指标
    Show {
        #[arg(value_name = "VERSION", help = "版本号 (如 v1, v2) 或物理名称，省略时默认为当前活跃版本")]
        target_version: Option<String>,
    },

    /// 提交并创建新策略版本 (推进分支指针)
    Commit {
        #[arg(short = 'm', long, help = "版本提交说明 / 变更信息", required = true)]
        message: String,

        #[arg(short = 'n', long, help = "策略物理文件夹名称 (可选，默认自动递增命名)")]
        name: Option<String>,

        #[arg(short = 't', long, help = "策略版本标题 (可选)")]
        title: Option<String>,

        #[arg(long, help = "指定父版本号 (默认从当前活跃版本派生)")]
        from: Option<String>,

        #[arg(short = 'b', long, help = "指定提交所属分支 (默认当前活跃分支)")]
        branch: Option<String>,

        #[arg(long, help = "创建空目录版本 (不克隆父版本文件)")]
        empty: bool,
    },

    /// 检出切换分支或策略版本
    Checkout {
        #[arg(help = "目标分支名或版本号 (如 main, v2)")]
        target: Option<String>,

        #[arg(short = 'b', help = "创建新分支并立即切换检出")]
        create_branch: Option<String>,
    },

    /// 分支管理 (列出、创建、删除、重命名)
    Branch {
        #[arg(help = "新分支名称 (省略时列出所有分支)")]
        name: Option<String>,

        #[arg(short = 'd', long, help = "删除指定分支")]
        delete: Option<String>,

        #[arg(short = 'm', long, num_args = 2, value_names = ["OLD", "NEW"], help = "重命名分支")]
        rename: Option<Vec<String>>,
    },

    /// 合并分支或多父策略版本
    Merge {
        #[arg(help = "要合并的目标分支或版本号", required = true)]
        target: String,

        #[arg(short = 'm', long, help = "合并提交说明", required = true)]
        message: String,

        #[arg(short = 'n', long, help = "合并后新策略物理文件夹名称")]
        name: Option<String>,

        #[arg(long, help = "指定代码底座来源的父版本 (默认当前活跃版本)")]
        seed: Option<String>,

        #[arg(short = 'b', long, help = "指定合并所属分支 (默认当前活跃分支)")]
        branch: Option<String>,
    },

    /// 比对两个版本或指定文件的差异
    Diff {
        #[arg(help = "基准版本号 (如 v1)")]
        base: String,

        #[arg(help = "目标版本号 (如 v2)")]
        target: String,

        #[arg(short = 'p', long, help = "比对指定相对文件路径")]
        path: Option<String>,

        #[arg(long, help = "仅输出文件增删统计摘要")]
        stat: bool,
    },

    /// 查看策略演进拓扑历史
    Log {
        #[arg(short = 'n', long, help = "限制输出的最大记录条数")]
        limit: Option<usize>,

        #[arg(long, help = "单行紧凑模式")]
        oneline: bool,
    },

    /// 业务标签管理 (列出、创建、删除)
    Tag {
        #[arg(help = "标签名称 (省略时列出所有标签)")]
        name: Option<String>,

        #[arg(value_name = "VERSION", help = "目标版本号 (默认为当前活跃版本)")]
        target_version: Option<String>,

        #[arg(short = 'd', long, help = "删除指定标签")]
        delete: Option<String>,
    },

    /// 物理锁定策略版本 (防止误改误删)
    Lock {
        #[arg(value_name = "VERSION", help = "版本号 (默认当前活跃版本)")]
        target_version: Option<String>,
    },

    /// 解除策略版本的物理锁定
    Unlock {
        #[arg(value_name = "VERSION", help = "版本号 (默认当前活跃版本)")]
        target_version: Option<String>,
    },

    /// 扫描物理磁盘目录自愈拓扑与流水号
    Reindex,

    /// 灾备快照归档管理
    Backup {
        #[command(subcommand)]
        action: Option<BackupCommands>,
    },
}

#[derive(Subcommand, Debug, Clone, PartialEq)]
pub enum BackupCommands {
    /// 创建全库灾备 ZIP 快照
    Create {
        #[arg(short = 'm', long, help = "备份快照描述说明")]
        message: Option<String>,
    },
    /// 列出所有历史灾备快照
    List,
    /// 还原指定备份快照
    Restore {
        #[arg(help = "快照文件名 (如 20260905_120000_backup.zip)")]
        filename: String,
    },
}

/// 向上追溯查找包含 index.yaml 的工作区根目录
pub fn find_workspace_root(custom: Option<&Path>) -> Result<PathBuf, VcsError> {
    if let Some(p) = custom {
        let candidate = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        if candidate.join("index.yaml").is_file() {
            return Ok(candidate);
        }
        return Err(VcsError::WorkspaceNotFound(format!(
            "指定的路径未找到有效的策略工作区 (未找到 index.yaml): {:?}",
            candidate
        )));
    }

    let start = std::env::current_dir().map_err(|e| VcsError::IoError(e.to_string()))?;
    let mut curr = Some(start.as_path());

    while let Some(dir) = curr {
        if dir.join("index.yaml").is_file() {
            return Ok(dir.to_path_buf());
        }
        curr = dir.parent();
    }

    // 若当前目录树未找到，尝试从全局配置中读取最后一次打开的有效工作区
    if let Ok(cfg) = WorkspaceManager::load_global_config() {
        if let Some(first) = cfg.recent_workspaces.first() {
            let p = PathBuf::from(first);
            if p.join("index.yaml").is_file() {
                return Ok(p);
            }
        }
    }

    Err(VcsError::WorkspaceNotFound(
        "当前目录及其父级目录中未找到策略工作区 (缺少 index.yaml)。\n请在策略仓库目录下运行，或使用 'cqvcs init' 初始化，或使用 '-C <PATH>' 指定路径。".to_string(),
    ))
}

/// 执行常规策略版本控制命令行指令
pub fn run_cli_command(cli: &Cli, cmd: &Commands) -> Result<(), VcsError> {
    let index_mgr = IndexManager::new();

    match cmd {
        Commands::Gui | Commands::Server { .. } => {
            Err(VcsError::InvalidOperation(
                "GUI 与 Server 命令由系统入口调度，不在此处执行".to_string(),
            ))
        }

        Commands::Init { path, name } => {
            let target_path = match path {
                Some(p) => p.clone(),
                None => {
                    if let Some(ws) = &cli.workspace {
                        ws.clone()
                    } else {
                        std::env::current_dir().map_err(|e| VcsError::IoError(e.to_string()))?
                    }
                }
            };
            std::fs::create_dir_all(&target_path)?;

            let ws_name = name.clone().unwrap_or_else(|| {
                target_path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "CarrotQuant-Workspace".to_string())
            });

            let index = index_mgr.init_index(&target_path, &ws_name)?;

            // 补充默认 .vcsignore
            let ignore_path = target_path.join(".vcsignore");
            if !ignore_path.exists() {
                let default_ignore = "# CarrotQuant VCS 忽略规则\n__pycache__/\n*.pyc\n.ipynb_checkpoints/\n.DS_Store\n*.tmp\n";
                let _ = std::fs::write(&ignore_path, default_ignore);
            }

            let _ = WorkspaceManager::add_recent_workspace(&target_path.to_string_lossy());

            if cli.json {
                println!(
                    "{}",
                    json!({
                        "success": true,
                        "workspace_name": ws_name,
                        "workspace_path": target_path.to_string_lossy().replace('\\', "/"),
                        "active_branch": index.active_branch,
                    })
                );
            } else {
                println!(
                    "已成功在 {:?} 初始化策略工作区 [{}]",
                    target_path, ws_name
                );
            }
            Ok(())
        }

        Commands::Status => {
            let ws_path = find_workspace_root(cli.workspace.as_deref())?;
            let index = index_mgr.read_index(&ws_path)?;

            if cli.json {
                let active_detail = match &index.active_version {
                    Some(v) => index_mgr.get_version_detail(&ws_path, &index, v).ok(),
                    None => None,
                };
                println!(
                    "{}",
                    json!({
                        "success": true,
                        "workspace_name": index.workspace_name,
                        "workspace_path": ws_path.to_string_lossy().replace('\\', "/"),
                        "active_branch": index.active_branch,
                        "active_version": index.active_version,
                        "active_detail": active_detail,
                        "versions_count": index.versions.len(),
                        "branches": index.branches,
                        "tags": index.tags,
                    })
                );
            } else {
                println!("工作区: {}", index.workspace_name);
                println!("路径:   {}", ws_path.display());
                println!("当前分支: \x1b[1;32m{}\x1b[0m", index.active_branch);
                if let Some(act) = &index.active_version {
                    if let Ok(detail) = index_mgr.get_version_detail(&ws_path, &index, act) {
                        let lock_badge = if detail.is_locked { " [已锁定]" } else { "" };
                        println!(
                            "当前版本: \x1b[1;36m{}\x1b[0m ({}) - {}{}",
                            detail.id, detail.meta.name, detail.meta.title, lock_badge
                        );
                    } else {
                        println!("当前版本: {}", act);
                    }
                } else {
                    println!("当前版本: (空)");
                }
                println!("版本总数: {}", index.versions.len());
            }
            Ok(())
        }

        Commands::Show { target_version } => {
            let ws_path = find_workspace_root(cli.workspace.as_deref())?;
            let index = index_mgr.read_index(&ws_path)?;

            let target_id = match target_version {
                Some(v) => {
                    if index.versions.contains_key(v) {
                        v.clone()
                    } else {
                        let mut found = None;
                        for (vid, meta) in &index.versions {
                            if meta.name == *v {
                                found = Some(vid.clone());
                                break;
                            }
                        }
                        found.ok_or_else(|| VcsError::VersionNotFound(v.clone()))?
                    }
                }
                None => index.active_version.clone().ok_or_else(|| {
                    VcsError::InvalidOperation("当前工作区尚未激活任何版本，请显式指定版本号".to_string())
                })?,
            };

            let detail = index_mgr.get_version_detail(&ws_path, &index, &target_id)?;

            if cli.json {
                println!("{}", serde_json::to_string_pretty(&detail).unwrap());
            } else {
                let lock_badge = if detail.is_locked { " [已物理锁定]" } else { "" };
                let active_badge = if detail.is_active { " [当前活跃 HEAD]" } else { "" };
                println!("版本标识: \x1b[1;36m{}\x1b[0m{}{}", detail.id, active_badge, lock_badge);
                println!("物理目录: {}", detail.meta.name);
                println!("所属分支: {}", detail.meta.branch);
                println!("版本标题: {}", detail.meta.title);
                println!("创建时间: {}", detail.meta.created_at);
                println!("父级节点: {:?}", detail.meta.parents);
                if !detail.tags.is_empty() {
                    println!("业务标签: {}", detail.tags.join(", "));
                }
                if !detail.meta.summary.is_empty() {
                    println!("变更说明: {}", detail.meta.summary);
                }
                if let Some(metrics) = &detail.metrics {
                    println!("\n[回测产物指标]");
                    if let Some(map) = metrics.as_object() {
                        for (k, v) in map {
                            println!("  - {}: {}", k, v);
                        }
                    } else {
                        println!("  {}", metrics);
                    }
                }
            }
            Ok(())
        }

        Commands::Commit {
            message,
            name,
            title,
            from,
            branch,
            empty,
        } => {
            let ws_path = find_workspace_root(cli.workspace.as_deref())?;
            let index = index_mgr.read_index(&ws_path)?;

            let target_branch = branch.clone().unwrap_or_else(|| index.active_branch.clone());
            let parent_id = if *empty {
                None
            } else {
                from.clone().or_else(|| index.active_version.clone())
            };

            let detail = VersionService::create_version(
                &ws_path,
                &index_mgr,
                CreateVersionArgs {
                    name: name.clone().unwrap_or_default(),
                    title: title.clone().unwrap_or_else(|| message.clone()),
                    summary: message.clone(),
                    parent: parent_id,
                    branch: target_branch,
                    is_empty: *empty,
                },
            )?;

            if cli.json {
                println!("{}", json!({ "success": true, "version": detail }));
            } else {
                println!(
                    "[{}] 提交成功: \x1b[1;36m{}\x1b[0m ({}) - {}",
                    detail.meta.branch, detail.id, detail.meta.name, detail.meta.title
                );
            }
            Ok(())
        }

        Commands::Checkout {
            target,
            create_branch,
        } => {
            let ws_path = find_workspace_root(cli.workspace.as_deref())?;

            if let Some(new_br) = create_branch {
                let start_ver = target.as_deref();
                let (act_br, act_ver) =
                    BranchService::checkout_new_branch(&ws_path, &index_mgr, new_br, start_ver)?;
                if cli.json {
                    println!(
                        "{}",
                        json!({ "success": true, "branch": act_br, "version": act_ver })
                    );
                } else {
                    println!("已创建并检出至新分支 '\x1b[1;32m{}\x1b[0m'", act_br);
                }
                return Ok(());
            }

            let tgt = target.as_deref().ok_or_else(|| {
                VcsError::InvalidOperation("请指定要检出的分支名或版本号 (或使用 -b 创建分支)".to_string())
            })?;

            let (act_br, act_ver) = BranchService::checkout(&ws_path, &index_mgr, tgt)?;

            if cli.json {
                println!(
                    "{}",
                    json!({ "success": true, "branch": act_br, "version": act_ver })
                );
            } else {
                println!(
                    "已检出至分支 '\x1b[1;32m{}\x1b[0m' (当前版本: {})",
                    act_br,
                    act_ver.as_deref().unwrap_or("(无)")
                );
            }
            Ok(())
        }

        Commands::Branch { name, delete, rename } => {
            let ws_path = find_workspace_root(cli.workspace.as_deref())?;

            if let Some(del_name) = delete {
                BranchService::delete_branch(&ws_path, &index_mgr, del_name)?;
                if cli.json {
                    println!("{}", json!({ "success": true, "deleted_branch": del_name }));
                } else {
                    println!("已删除分支 '{}'", del_name);
                }
                return Ok(());
            }

            if let Some(args) = rename {
                if args.len() == 2 {
                    BranchService::rename_branch(&ws_path, &index_mgr, &args[0], &args[1])?;
                    if cli.json {
                        println!(
                            "{}",
                            json!({ "success": true, "old_name": &args[0], "new_name": &args[1] })
                        );
                    } else {
                        println!("已将分支 '{}' 重命名为 '{}'", args[0], args[1]);
                    }
                    return Ok(());
                }
            }

            if let Some(new_name) = name {
                BranchService::create_branch(&ws_path, &index_mgr, new_name, None)?;
                if cli.json {
                    println!("{}", json!({ "success": true, "created_branch": new_name }));
                } else {
                    println!("已创建新分支 '\x1b[1;32m{}\x1b[0m'", new_name);
                }
                return Ok(());
            }

            // 列出分支
            let index = index_mgr.read_index(&ws_path)?;
            if cli.json {
                println!(
                    "{}",
                    json!({
                        "success": true,
                        "active_branch": index.active_branch,
                        "branches": index.branches
                    })
                );
            } else {
                for (b_name, b_ver) in &index.branches {
                    if *b_name == index.active_branch {
                        println!("* \x1b[1;32m{}\x1b[0m -> {}", b_name, b_ver);
                    } else {
                        println!("  {} -> {}", b_name, b_ver);
                    }
                }
            }
            Ok(())
        }

        Commands::Merge {
            target,
            message,
            name,
            seed,
            branch,
        } => {
            let ws_path = find_workspace_root(cli.workspace.as_deref())?;
            let index = index_mgr.read_index(&ws_path)?;

            let current_ver = index.active_version.clone().ok_or_else(|| {
                VcsError::InvalidOperation("当前工作区尚未激活任何版本，无法执行合并".to_string())
            })?;

            // 解析 target 是分支还是版本
            let target_ver = if let Some(v) = index.branches.get(target) {
                v.clone()
            } else if index.versions.contains_key(target) {
                target.clone()
            } else {
                let mut found = None;
                for (vid, meta) in &index.versions {
                    if meta.name == *target {
                        found = Some(vid.clone());
                        break;
                    }
                }
                found.ok_or_else(|| VcsError::VersionNotFound(target.clone()))?
            };

            if current_ver == target_ver {
                return Err(VcsError::InvalidOperation(
                    "不能将当前版本与自身进行合并".to_string(),
                ));
            }

            let target_branch = branch.clone().unwrap_or_else(|| index.active_branch.clone());
            let parents = vec![current_ver, target_ver];

            let detail = VersionService::merge_versions(
                &ws_path,
                &index_mgr,
                MergeVersionsArgs {
                    name: name.clone().unwrap_or_default(),
                    title: message.clone(),
                    summary: message.clone(),
                    parents,
                    branch: target_branch,
                    seed_parent: seed.clone(),
                },
            )?;

            if cli.json {
                println!("{}", json!({ "success": true, "version": detail }));
            } else {
                println!(
                    "合并完成: \x1b[1;36m{}\x1b[0m ({}) - {}",
                    detail.id, detail.meta.name, detail.meta.title
                );
            }
            Ok(())
        }

        Commands::Diff {
            base,
            target,
            path,
            stat,
        } => {
            let ws_path = find_workspace_root(cli.workspace.as_deref())?;
            let index = index_mgr.read_index(&ws_path)?;

            let base_dir_name = index
                .versions
                .get(base)
                .map(|m| if m.name.is_empty() { base } else { &m.name })
                .ok_or_else(|| VcsError::VersionNotFound(base.clone()))?;

            let target_dir_name = index
                .versions
                .get(target)
                .map(|m| if m.name.is_empty() { target } else { &m.name })
                .ok_or_else(|| VcsError::VersionNotFound(target.clone()))?;

            let mut res = DiffEngine::compute_diff(
                &ws_path,
                base_dir_name,
                target_dir_name,
                path.as_deref(),
            )?;
            res.base_version = base.clone();
            res.target_version = target.clone();

            if cli.json {
                println!("{}", serde_json::to_string_pretty(&res).unwrap());
            } else if *stat {
                println!("变动文件统计 ({} -> {}):", base, target);
                for file in &res.changed_files {
                    println!("  {:?} {}", file.status, file.path);
                }
            } else if let Some(fd) = &res.file_diff {
                println!("=== 比对文件: {} ===", fd.path);
                if fd.is_binary {
                    println!("(二进制文件差异)");
                } else {
                    let diff = similar::TextDiff::from_lines(&fd.base_content, &fd.target_content);
                    for change in diff.iter_all_changes() {
                        let sign = match change.tag() {
                            similar::ChangeTag::Delete => "\x1b[31m-\x1b[0m",
                            similar::ChangeTag::Insert => "\x1b[32m+\x1b[0m",
                            similar::ChangeTag::Equal => " ",
                        };
                        print!("{}{}", sign, change);
                    }
                }
            } else {
                println!("变动文件清单 ({} -> {}):", base, target);
                for file in &res.changed_files {
                    println!("  {:8?} {}", file.status, file.path);
                }
            }
            Ok(())
        }

        Commands::Log { limit, oneline } => {
            let ws_path = find_workspace_root(cli.workspace.as_deref())?;
            let index = index_mgr.read_index(&ws_path)?;
            let dag = DagEngine::build_dag_graph(&ws_path, &index_mgr, &index)?;

            let mut nodes = dag.nodes;
            nodes.sort_by(|a, b| {
                let na = IndexManager::extract_version_number(&a.id).unwrap_or(0);
                let nb = IndexManager::extract_version_number(&b.id).unwrap_or(0);
                nb.cmp(&na) // 逆序展示最新提交在前
            });

            if let Some(l) = limit {
                nodes.truncate(*l);
            }

            if cli.json {
                println!("{}", serde_json::to_string_pretty(&nodes).unwrap());
            } else {
                for node in nodes {
                    let v = &node.data.version;
                    let lock_str = if v.is_locked { " [锁]" } else { "" };
                    let act_str = if index.active_version.as_deref() == Some(&node.id) {
                        " \x1b[1;32m(HEAD)\x1b[0m"
                    } else {
                        ""
                    };
                    if *oneline {
                        println!(
                            "\x1b[1;36m{}\x1b[0m{} [{}] {} ({}){}",
                            node.id, act_str, v.meta.branch, v.meta.title, v.meta.name, lock_str
                        );
                    } else {
                        println!(
                            "版本: \x1b[1;36m{}\x1b[0m{} [{}] ({}){}",
                            node.id, act_str, v.meta.branch, v.meta.name, lock_str
                        );
                        println!("标题: {}", v.meta.title);
                        println!("时间: {}", v.meta.created_at);
                        println!("父级: {:?}", v.meta.parents);
                        if !v.meta.summary.is_empty() {
                            println!("说明: {}", v.meta.summary);
                        }
                        println!();
                    }
                }
            }
            Ok(())
        }

        Commands::Tag { name, target_version, delete } => {
            let ws_path = find_workspace_root(cli.workspace.as_deref())?;

            if let Some(del_name) = delete {
                BranchService::delete_tag(&ws_path, &index_mgr, del_name)?;
                if cli.json {
                    println!("{}", json!({ "success": true, "deleted_tag": del_name }));
                } else {
                    println!("已删除标签 '{}'", del_name);
                }
                return Ok(());
            }

            if let Some(t_name) = name {
                let v_id = match target_version {
                    Some(v) => v.clone(),
                    None => {
                        let idx = index_mgr.read_index(&ws_path)?;
                        idx.active_version.ok_or_else(|| {
                            VcsError::InvalidOperation("当前工作区未激活版本，请显式指定目标版本".to_string())
                        })?
                    }
                };
                BranchService::set_tag(&ws_path, &index_mgr, t_name, &v_id)?;
                if cli.json {
                    println!("{}", json!({ "success": true, "tag": t_name, "version": v_id }));
                } else {
                    println!("已为版本 {} 创建标签 '\x1b[1;33m{}\x1b[0m'", v_id, t_name);
                }
                return Ok(());
            }

            // 列出标签
            let index = index_mgr.read_index(&ws_path)?;
            if cli.json {
                println!("{}", json!({ "success": true, "tags": index.tags }));
            } else {
                for (t, v) in &index.tags {
                    println!("  \x1b[1;33m{}\x1b[0m -> {}", t, v);
                }
            }
            Ok(())
        }

        Commands::Lock { target_version } => {
            let ws_path = find_workspace_root(cli.workspace.as_deref())?;
            let index = index_mgr.read_index(&ws_path)?;
            let v_id = target_version.clone().or(index.active_version).ok_or_else(|| {
                VcsError::InvalidOperation("当前未激活版本，请显式指定待锁定的版本".to_string())
            })?;
            let meta = index
                .versions
                .get(&v_id)
                .ok_or_else(|| VcsError::VersionNotFound(v_id.clone()))?;
            let dir_name = if meta.name.is_empty() { &v_id } else { &meta.name };
            lock_manager::lock_version(&ws_path.join(dir_name))?;

            if cli.json {
                println!("{}", json!({ "success": true, "locked_version": v_id }));
            } else {
                println!("已锁定版本 {} (创建物理 .lock 保护)", v_id);
            }
            Ok(())
        }

        Commands::Unlock { target_version } => {
            let ws_path = find_workspace_root(cli.workspace.as_deref())?;
            let index = index_mgr.read_index(&ws_path)?;
            let v_id = target_version.clone().or(index.active_version).ok_or_else(|| {
                VcsError::InvalidOperation("当前未激活版本，请显式指定待解锁的版本".to_string())
            })?;
            let meta = index
                .versions
                .get(&v_id)
                .ok_or_else(|| VcsError::VersionNotFound(v_id.clone()))?;
            let dir_name = if meta.name.is_empty() { &v_id } else { &meta.name };
            lock_manager::unlock_version(&ws_path.join(dir_name))?;

            if cli.json {
                println!("{}", json!({ "success": true, "unlocked_version": v_id }));
            } else {
                println!("已解除版本 {} 的物理锁定", v_id);
            }
            Ok(())
        }

        Commands::Reindex => {
            let ws_path = match cli.workspace.as_deref() {
                Some(p) => p.canonicalize().unwrap_or_else(|_| p.to_path_buf()),
                None => match find_workspace_root(None) {
                    Ok(p) => p,
                    Err(_) => std::env::current_dir().map_err(|e| VcsError::IoError(e.to_string()))?,
                },
            };
            let ws_mgr = WorkspaceManager::new();
            let _ = ws_mgr.open_workspace(&ws_path)?;
            let res = ws_mgr.reindex()?;

            if cli.json {
                println!("{}", serde_json::to_string_pretty(&res).unwrap());
            } else {
                println!(
                    "自愈完成: 扫描 {} 个磁盘目录，修复/纳入 {} 个节点",
                    res.scanned_count, res.fixed_nodes
                );
            }
            Ok(())
        }

        Commands::Backup { action } => {
            let ws_path = find_workspace_root(cli.workspace.as_deref())?;
            let index = index_mgr.read_index(&ws_path)?;

            match action.as_ref().unwrap_or(&BackupCommands::List) {
                BackupCommands::Create { message } => {
                    let backup = BackupEngine::create_backup(
                        &ws_path,
                        &index.workspace_name,
                        message.as_deref(),
                    )?;
                    if cli.json {
                        println!("{}", serde_json::to_string_pretty(&backup).unwrap());
                    } else {
                        println!("备份已生成: {} ({} 字节)", backup.filename, backup.size_bytes);
                    }
                }
                BackupCommands::List => {
                    let list = BackupEngine::list_backups(&ws_path)?;
                    if cli.json {
                        println!("{}", serde_json::to_string_pretty(&list).unwrap());
                    } else {
                        println!("灾备快照列表 (.backup/):");
                        for b in list {
                            println!("  {} ({} 字节) - {}", b.filename, b.size_bytes, b.created_at);
                        }
                    }
                }
                BackupCommands::Restore { filename } => {
                    BackupEngine::restore_backup(&ws_path, filename)?;
                    if cli.json {
                        println!("{}", json!({ "success": true, "restored_backup": filename }));
                    } else {
                        println!("成功从快照归档 {} 还原工作区！", filename);
                    }
                }
            }
            Ok(())
        }
    }
}

/// 执行子命令并返回语义化进程退出码
pub fn execute_cli_subcommand(cli: &Cli, cmd: &Commands) -> ExitCode {
    let is_json = cli.json;
    match run_cli_command(cli, cmd) {
        Ok(_) => ExitCode::SUCCESS,
        Err(err) => {
            if is_json {
                eprintln!(
                    "{}",
                    json!({
                        "success": false,
                        "error": err.to_string(),
                        "error_code": err.error_code()
                    })
                );
            } else {
                eprintln!("\x1b[1;31merror:\x1b[0m {}", err);
            }
            ExitCode::from(1)
        }
    }
}
