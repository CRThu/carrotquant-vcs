mod args;
mod doctor;
mod output;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub use args::{Cli, Commands, MetricCommands, TrashCommands};

use crate::core::branch_service::BranchService;
use crate::core::dag_engine::DagEngine;
use crate::core::diff_engine::DiffEngine;
use crate::core::index_manager::{IndexManager, INDEX_FILENAME};
use crate::core::lock_manager;
use crate::core::trash_manager::TrashManager;
use crate::core::version_service::{
    CreateVersionArgs, MergeVersionsArgs, UpdateVersionArgs, VersionService,
};
use crate::core::workspace::WorkspaceManager;
use crate::errors::VcsError;
use crate::models::{FileChangeStatus, WorkspaceIndex};
use doctor::run_doctor;
use output::{normalize_abs_path, paint, paint_err, print_metric_comparison, version_abs_path};

/// 读取 -s / -F 说明输入（-F '-' 从 stdin 读取；自动去除末尾单个换行符，统一校验非空）
fn read_summary_input(
    inline: Option<&str>,
    file: Option<&Path>,
    required: bool,
) -> Result<Option<String>, VcsError> {
    if let Some(m) = inline {
        if required && m.trim().is_empty() {
            return Err(VcsError::InvalidOperation("说明内容不能为空".to_string()));
        }
        return Ok(Some(m.to_string()));
    }
    if let Some(path) = file {
        let content = if path == Path::new("-") {
            use std::io::Read;
            let mut buf = String::new();
            std::io::stdin()
                .read_to_string(&mut buf)
                .map_err(|e| VcsError::IoError(format!("从 stdin 读取说明失败: {}", e)))?;
            buf
        } else {
            std::fs::read_to_string(path).map_err(|e| {
                VcsError::IoError(format!("读取说明文件 {:?} 失败: {}", path, e))
            })?
        };
        let trimmed = content
            .strip_suffix("\r\n")
            .or_else(|| content.strip_suffix('\n'))
            .unwrap_or(&content)
            .to_string();
        if required && trimmed.trim().is_empty() {
            return Err(VcsError::InvalidOperation("说明内容不能为空".to_string()));
        }
        return Ok(Some(trimmed));
    }
    if required {
        return Err(VcsError::InvalidOperation("请通过 -s/--summary 或 -F/--summary-file 提供说明内容".to_string()));
    }
    Ok(None)
}

/// 校验 CLI 显式传入的可选参数不得为空白（省略返回 Ok(None)）
fn reject_blank_cli_opt(raw: Option<&str>, flag: &str) -> Result<Option<String>, VcsError> {
    match raw {
        None => Ok(None),
        Some(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return Err(VcsError::InvalidOperation(format!("{} 不能为空", flag)));
            }
            Ok(Some(trimmed.to_string()))
        }
    }
}

/// 从多行说明中提取首条非空行作为默认标题，避免换行破坏卡片与 --oneline 展示
fn default_title_from_message(msg: &str) -> String {
    msg.lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or(msg)
        .trim()
        .to_string()
}

/// 向上追溯查找包含 cqvcs.yaml 的工作区根目录
pub fn find_workspace_root(custom: Option<&Path>) -> Result<PathBuf, VcsError> {
    if let Some(p) = custom {
        let candidate = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        if candidate.join(INDEX_FILENAME).is_file() {
            return Ok(candidate);
        }
        return Err(VcsError::WorkspaceNotFound(format!(
            "指定的路径未找到有效的策略工作区 (未找到 {}): {:?}",
            INDEX_FILENAME, candidate
        )));
    }

    let start = std::env::current_dir().map_err(|e| VcsError::IoError(e.to_string()))?;
    for dir in start.ancestors() {
        if dir.join(INDEX_FILENAME).is_file() {
            return Ok(dir.to_path_buf());
        }
    }

    Err(VcsError::WorkspaceNotFound(format!(
        "当前目录及其父级目录中未找到策略工作区 (缺少 {})。\n请在策略仓库目录下运行，或使用 'cqvcs init' 初始化，或使用 '-C <PATH>' 指定路径。",
        INDEX_FILENAME
    )))
}

fn open_ws(cli: &Cli) -> Result<PathBuf, VcsError> {
    find_workspace_root(cli.workspace.as_deref())
}

fn open_ws_index(cli: &Cli, index_mgr: &IndexManager) -> Result<(PathBuf, WorkspaceIndex), VcsError> {
    let ws_path = open_ws(cli)?;
    let index = index_mgr.read_index(&ws_path)?;
    Ok((ws_path, index))
}

/// 统一执行锁 / 解锁（复用 core::lock_manager 单点事务入口）
fn run_lock_action(
    ws_path: &Path,
    index_mgr: &IndexManager,
    target_ref: Option<&str>,
    lock: bool,
) -> Result<String, VcsError> {
    lock_manager::set_lock_by_ref(ws_path, index_mgr, target_ref.unwrap_or("HEAD"), lock)
}

/// 执行常规策略版本控制命令行指令，返回语义化退出码
pub fn run_cli_command(cli: &Cli, cmd: &Commands) -> Result<ExitCode, VcsError> {
    let index_mgr = IndexManager::new();

    match cmd {
        Commands::Server { .. } => Err(VcsError::InvalidOperation(
            "Server 命令由系统入口调度，不在此处执行".to_string(),
        )),

        Commands::Init {
            path,
            name,
            metric_source,
        } => {
            let target_path = match path {
                Some(p) => p.clone(),
                None => match cli.workspace.clone() {
                    Some(p) => p,
                    None => std::env::current_dir().map_err(|e| VcsError::IoError(e.to_string()))?,
                },
            };
            let index = WorkspaceManager::init_workspace_dir(
                &index_mgr,
                &target_path,
                name.as_deref(),
                metric_source.as_deref(),
            )?;
            println!(
                "已初始化工作区 [{}] ({}), 活跃分支: {}",
                index.name,
                normalize_abs_path(&target_path),
                index.active_branch
            );
            if let Some(md) = &index.metric_display {
                println!("指标来源: {}", md.source_file);
            }
            Ok(ExitCode::SUCCESS)
        }

        Commands::Status => {
            let (ws_path, index) = open_ws_index(cli, &index_mgr)?;
            let active_detail = match index.active_version.as_deref() {
                Some(v) => Some(index_mgr.get_version_detail(&ws_path, &index, v)?),
                None => None,
            };

            println!("工作区:   {}", index.name);
            println!("路径:     {}", normalize_abs_path(&ws_path));
            println!("当前分支: {}", paint(&index.active_branch, "1;32"));
            match (&index.active_version, &active_detail) {
                (_, Some(detail)) => {
                    let lock_badge = if detail.is_locked { " [已锁定]" } else { "" };
                    println!(
                        "当前版本: {} ({}) - {}{}",
                        paint(&detail.id, "1;36"),
                        detail.meta.dir,
                        detail.meta.title,
                        lock_badge
                    );
                    println!("版本路径: {}", version_abs_path(&ws_path, detail));
                }
                (Some(act), None) => println!("当前版本: {}", act),
                (None, None) => println!("当前版本: (空)"),
            }
            println!("版本总数: {}", index.versions.len());
            if !index.branches.is_empty() {
                let items: Vec<String> = index
                    .branches
                    .iter()
                    .map(|(b, v)| format!("{}->{}", b, v.as_deref().unwrap_or("(空)")))
                    .collect();
                println!("分支:     {}", items.join(", "));
            }
            if !index.tags.is_empty() {
                let items: Vec<String> = index
                    .tags
                    .iter()
                    .map(|(t, v)| format!("{}->{}", t, v))
                    .collect();
                println!("标签:     {}", items.join(", "));
            }
            Ok(ExitCode::SUCCESS)
        }

        Commands::Config { name } => {
            let ws_path = open_ws(cli)?;
            if let Some(raw_name) = name {
                let trimmed = raw_name.trim();
                if trimmed.is_empty() {
                    return Err(VcsError::InvalidOperation("工作区名称不能为空".to_string()));
                }
                let new_name = trimmed.to_string();
                index_mgr.mutate_index(&ws_path, |index| {
                    index.name = new_name.clone();
                    Ok(())
                })?;
                println!("已更新工作区名称: {}", new_name);
            } else {
                let index = index_mgr.read_index(&ws_path)?;
                println!("工作区名称: {}", index.name);
                println!("当前分支:   {}", index.active_branch);
                println!(
                    "当前版本:   {}",
                    index.active_version.as_deref().unwrap_or("(空)")
                );
            }
            Ok(ExitCode::SUCCESS)
        }

        Commands::Path { target_version } => {
            let (ws_path, index) = open_ws_index(cli, &index_mgr)?;
            let target_id =
                IndexManager::resolve_ref(&index, target_version.as_deref().unwrap_or("HEAD"))?;
            let meta = index
                .versions
                .get(&target_id)
                .ok_or_else(|| VcsError::VersionNotFound(target_id.clone()))?;
            let abs_dir = IndexManager::resolve_version_dir(&ws_path, &target_id, meta)?;
            if !abs_dir.is_dir() {
                return Err(VcsError::VersionNotFound(format!(
                    "版本 '{}' 对应的物理目录不存在: {}",
                    target_id,
                    normalize_abs_path(&abs_dir)
                )));
            }
            println!("{}", normalize_abs_path(&abs_dir));
            Ok(ExitCode::SUCCESS)
        }

        Commands::Show { target_version } => {
            let (ws_path, index) = open_ws_index(cli, &index_mgr)?;
            let target_id =
                IndexManager::resolve_ref(&index, target_version.as_deref().unwrap_or("HEAD"))?;
            let detail = index_mgr.get_version_detail(&ws_path, &index, &target_id)?;
            let abs_path = version_abs_path(&ws_path, &detail);

            let lock_badge = if detail.is_locked { " [已锁定]" } else { "" };
            let active_badge = if detail.is_active { " [当前活跃 HEAD]" } else { "" };
            println!("版本标识: {}{}{}", paint(&detail.id, "1;36"), active_badge, lock_badge);
            println!("物理目录: {} ({})", detail.meta.dir, abs_path);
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
            Ok(ExitCode::SUCCESS)
        }

        Commands::Fork {
            summary,
            summary_file,
            dir,
            title,
            from,
            branch,
            expect_head,
        } => {
            let ws_path = open_ws(cli)?;
            let final_msg = read_summary_input(summary.as_deref(), summary_file.as_deref(), true)?
                .ok_or_else(|| VcsError::InvalidOperation("请通过 -s/--summary 或 -F/--summary-file 提供说明内容".to_string()))?;
            let opt_dir = reject_blank_cli_opt(dir.as_deref(), "-d/--dir")?;
            let opt_branch = reject_blank_cli_opt(branch.as_deref(), "-b/--branch")?;
            let opt_title = reject_blank_cli_opt(title.as_deref(), "-t/--title")?;
            let detail = VersionService::fork_version(
                &ws_path,
                &index_mgr,
                CreateVersionArgs {
                    dir: opt_dir.unwrap_or_default(),
                    title: opt_title
                        .unwrap_or_else(|| default_title_from_message(&final_msg)),
                    summary: final_msg,
                    parent: from.clone(),
                    branch: opt_branch.unwrap_or_default(),
                    is_empty: false,
                    expect_head: expect_head.clone(),
                },
            )?;
            println!(
                "[{}] 已克隆派生: {} ({}) - {}\n路径: {}",
                detail.meta.branch,
                paint(&detail.id, "1;36"),
                detail.meta.dir,
                detail.meta.title,
                version_abs_path(&ws_path, &detail)
            );
            Ok(ExitCode::SUCCESS)
        }

        Commands::New {
            summary,
            summary_file,
            dir,
            title,
            from,
            root,
            branch,
            expect_head,
        } => {
            let ws_path = open_ws(cli)?;
            let final_msg = read_summary_input(summary.as_deref(), summary_file.as_deref(), true)?
                .ok_or_else(|| VcsError::InvalidOperation("请通过 -s/--summary 或 -F/--summary-file 提供说明内容".to_string()))?;
            let opt_dir = reject_blank_cli_opt(dir.as_deref(), "-d/--dir")?;
            let opt_branch = reject_blank_cli_opt(branch.as_deref(), "-b/--branch")?;
            let opt_title = reject_blank_cli_opt(title.as_deref(), "-t/--title")?;
            let detail = VersionService::create_empty_version(
                &ws_path,
                &index_mgr,
                CreateVersionArgs {
                    dir: opt_dir.unwrap_or_default(),
                    title: opt_title
                        .unwrap_or_else(|| default_title_from_message(&final_msg)),
                    summary: final_msg,
                    parent: from.clone(),
                    branch: opt_branch.unwrap_or_default(),
                    is_empty: true,
                    expect_head: expect_head.clone(),
                },
                *root,
            )?;
            println!(
                "[{}] 已创建空目录版本: {} ({}) - {}\n路径: {}",
                detail.meta.branch,
                paint(&detail.id, "1;36"),
                detail.meta.dir,
                detail.meta.title,
                version_abs_path(&ws_path, &detail)
            );
            Ok(ExitCode::SUCCESS)
        }

        Commands::Meta {
            target,
            dir,
            branch,
            parents,
            root,
            title,
            summary,
            summary_file,
        } => {
            let final_summary =
                read_summary_input(summary.as_deref(), summary_file.as_deref(), false)?;
            if let Some(d) = dir.as_deref() {
                if d.trim().is_empty() {
                    return Err(VcsError::InvalidOperation(
                        "目录名 (--dir) 不能为空".to_string(),
                    ));
                }
            }
            let final_parents = if *root {
                Some(Vec::new())
            } else {
                parents.clone()
            };
            if dir.is_none()
                && branch.is_none()
                && final_parents.is_none()
                && title.is_none()
                && final_summary.is_none()
            {
                return Err(VcsError::InvalidOperation(
                    "请至少指定一项更新字段: --dir / --branch / --parents / --root / --title / --summary (-s) / -F"
                        .to_string(),
                ));
            }
            let ws_path = open_ws(cli)?;

            let detail = VersionService::update_version_meta(
                &ws_path,
                &index_mgr,
                target,
                UpdateVersionArgs {
                    dir: dir.clone(),
                    branch: branch.clone(),
                    parents: final_parents,
                    title: title.clone(),
                    summary: final_summary,
                },
            )?;
            println!(
                "已更新版本 {} ({}) [{}] - {}\n路径: {}",
                paint(&detail.id, "1;36"),
                detail.meta.dir,
                detail.meta.branch,
                detail.meta.title,
                version_abs_path(&ws_path, &detail)
            );
            Ok(ExitCode::SUCCESS)
        }

        Commands::Delete { target, head } => {
            let ws_path = open_ws(cli)?;
            let ver_id =
                VersionService::delete_version(&ws_path, &index_mgr, target, head.as_deref())?;
            println!("已将版本 {} 移入回收站 (.trash/)", ver_id);
            Ok(ExitCode::SUCCESS)
        }

        Commands::Trash { action } => {
            let ws_path = open_ws(cli)?;
            match action.as_ref().unwrap_or(&TrashCommands::List) {
                TrashCommands::List => {
                    let items = index_mgr
                        .with_workspace_lock(&ws_path, || TrashManager::list_trash(&ws_path))?;
                    if items.is_empty() {
                        println!("回收站为空");
                        return Ok(ExitCode::SUCCESS);
                    }
                    println!("回收站 (.trash/):");
                    for item in &items {
                        let dir = item
                            .original_meta
                            .as_ref()
                            .map(|m| m.dir.as_str())
                            .unwrap_or("-");
                        println!("  {} ({}) - 删除于 {}", item.version_id, dir, item.deleted_at);
                    }
                }
                TrashCommands::Restore { version_id } => {
                    let meta = VersionService::restore_version(&ws_path, &index_mgr, version_id)?;
                    let dir_name = IndexManager::version_dir_name(version_id, &meta);
                    println!(
                        "已从回收站还原版本 {} ({})\n路径: {}",
                        version_id,
                        meta.dir,
                        normalize_abs_path(&ws_path.join(dir_name))
                    );
                }
                TrashCommands::Purge { yes } => {
                    if !*yes {
                        return Err(VcsError::InvalidOperation(
                            "永久清空回收站属于破坏性操作，请显式指定 --yes (-y) 确认".to_string(),
                        ));
                    }
                    index_mgr
                        .with_workspace_lock(&ws_path, || TrashManager::purge_trash(&ws_path))?;
                    println!("已清空回收站 (.trash/)");
                }
            }
            Ok(ExitCode::SUCCESS)
        }

        Commands::Switch {
            target,
            create_branch,
        } => {
            let ws_path = open_ws(cli)?;
            let (act_br, act_ver) = if let Some(br_name) = create_branch {
                BranchService::switch_branch(
                    &ws_path,
                    &index_mgr,
                    br_name,
                    target.as_deref(),
                )?
            } else {
                let tgt = target.as_deref().ok_or_else(|| {
                    VcsError::InvalidOperation(
                        "请指定版本引用 (HEAD / v{N} / 目录名 / 标签) 或使用 -b <BRANCH> 切换分支".to_string(),
                    )
                })?;
                BranchService::switch(&ws_path, &index_mgr, tgt)?
            };
            println!(
                "已切换至分支 '{}' (当前版本: {})",
                paint(&act_br, "1;32"),
                act_ver.as_deref().unwrap_or("(无)")
            );
            Ok(ExitCode::SUCCESS)
        }

        Commands::Branch {
            name,
            start_ref,
            delete,
            rename,
        } => {
            let ws_path = open_ws(cli)?;

            if let Some(del_name) = delete {
                BranchService::delete_branch(&ws_path, &index_mgr, del_name)?;
                println!("已删除分支 '{}'", del_name);
                return Ok(ExitCode::SUCCESS);
            }

            if let Some(args) = rename {
                BranchService::rename_branch(&ws_path, &index_mgr, &args[0], &args[1])?;
                println!("已将分支 '{}' 重命名为 '{}'", args[0], args[1]);
                return Ok(ExitCode::SUCCESS);
            }

            if let Some(new_name) = name {
                BranchService::create_branch(&ws_path, &index_mgr, new_name, start_ref.as_deref())?;
                println!("已创建新分支 '{}'", paint(new_name, "1;32"));
                return Ok(ExitCode::SUCCESS);
            }

            let index = index_mgr.read_index(&ws_path)?;
            for (b_name, b_ver) in &index.branches {
                let target_str = b_ver.as_deref().unwrap_or("(空)");
                if *b_name == index.active_branch {
                    println!("* {} -> {}", paint(b_name, "1;32"), target_str);
                } else {
                    println!("  {} -> {}", b_name, target_str);
                }
            }
            Ok(ExitCode::SUCCESS)
        }

        Commands::Merge {
            target,
            summary,
            summary_file,
            dir,
            title,
            base,
            branch,
            expect_head,
        } => {
            let ws_path = open_ws(cli)?;
            let final_msg = read_summary_input(summary.as_deref(), summary_file.as_deref(), true)?
                .ok_or_else(|| VcsError::InvalidOperation("请通过 -s/--summary 或 -F/--summary-file 提供说明内容".to_string()))?;
            let opt_dir = reject_blank_cli_opt(dir.as_deref(), "-d/--dir")?;
            let opt_branch = reject_blank_cli_opt(branch.as_deref(), "-b/--branch")?;
            let opt_title = reject_blank_cli_opt(title.as_deref(), "-t/--title")?;

            let detail = VersionService::merge_versions(
                &ws_path,
                &index_mgr,
                MergeVersionsArgs {
                    dir: opt_dir.unwrap_or_default(),
                    title: opt_title
                        .unwrap_or_else(|| default_title_from_message(&final_msg)),
                    summary: final_msg,
                    parents: vec!["HEAD".to_string(), target.clone()],
                    branch: opt_branch.unwrap_or_default(),
                    base_parent: base.clone(),
                    expect_head: expect_head.clone(),
                },
            )?;
            println!(
                "合并完成: {} ({}) - {}\n路径: {}",
                paint(&detail.id, "1;36"),
                detail.meta.dir,
                detail.meta.title,
                version_abs_path(&ws_path, &detail)
            );
            Ok(ExitCode::SUCCESS)
        }

        Commands::Diff {
            base,
            target,
            path,
            stat,
            all,
            name_only,
            unified,
        } => {
            let (ws_path, index) = open_ws_index(cli, &index_mgr)?;
            let res = DiffEngine::compute_diff_for_refs(
                &ws_path,
                &index,
                base,
                target,
                path.as_deref(),
            )?;
            let base_id = &res.base_version;
            let target_id = &res.target_version;

            if let Some(fd) = &res.file_diff {
                println!("=== 比对文件: {} ({} -> {}) ===", fd.path, base_id, target_id);
                if fd.is_binary {
                    println!("(二进制文件差异)");
                } else {
                    let diff = similar::TextDiff::from_lines(&fd.base_content, &fd.target_content);
                    print!(
                        "{}",
                        diff.unified_diff().context_radius(*unified).header(
                            &format!("{}/{}", base_id, fd.path),
                            &format!("{}/{}", target_id, fd.path)
                        )
                    );
                }
                return Ok(ExitCode::SUCCESS);
            }

            let (mut added, mut modified, mut deleted, mut unchanged) =
                (0usize, 0usize, 0usize, 0usize);
            for f in &res.changed_files {
                match f.status {
                    FileChangeStatus::Added => added += 1,
                    FileChangeStatus::Modified => modified += 1,
                    FileChangeStatus::Deleted => deleted += 1,
                    FileChangeStatus::Unchanged => unchanged += 1,
                }
            }

            // 默认只输出差异文件，仅显式传 --all 时包含 Unchanged
            let shown_files: Vec<_> = if *all {
                res.changed_files.iter().collect()
            } else {
                res.changed_files
                    .iter()
                    .filter(|f| f.status != FileChangeStatus::Unchanged)
                    .collect()
            };

            if *name_only {
                for file in &shown_files {
                    println!("{}", file.path);
                }
            } else if *stat {
                println!(
                    "变动统计 ({} -> {}): +{} ~{} -{} (未变 {})",
                    base_id, target_id, added, modified, deleted, unchanged
                );
                for file in &shown_files {
                    println!("  {:9?} {}", file.status, file.path);
                }
            } else if shown_files.is_empty() {
                println!("({} -> {}) 无差异", base_id, target_id);
            } else {
                println!("变动文件 ({} -> {}):", base_id, target_id);
                for file in &shown_files {
                    println!("  {:9?} {}", file.status, file.path);
                }
            }
            Ok(ExitCode::SUCCESS)
        }

        Commands::Log {
            limit,
            branch,
            oneline,
        } => {
            let (ws_path, index) = open_ws_index(cli, &index_mgr)?;
            DagEngine::detect_cycle(&index.versions)?;
            let branch_filter = match branch.as_deref() {
                Some(raw_br) => {
                    let br = raw_br.trim();
                    if br.is_empty() {
                        return Err(VcsError::InvalidOperation("分支名 (--branch) 不能为空".to_string()));
                    }
                    Some(br)
                }
                None => None,
            };
            // 先按拓扑排序并应用 --branch / --limit，避免读取无关版本的 .lock 与指标文件
            let mut ids = DagEngine::topo_order_ids_desc(&index.versions);
            if let Some(br) = branch_filter {
                ids.retain(|id| index.versions.get(id).is_some_and(|m| m.branch == br));
            }
            if let Some(l) = limit {
                ids.truncate(*l);
            }
            let mut details = Vec::with_capacity(ids.len());
            for id in &ids {
                details.push(index_mgr.get_version_detail(&ws_path, &index, id)?);
            }

            for v in &details {
                let lock_str = if v.is_locked { " [锁]" } else { "" };
                let act_str = if index.active_version.as_deref() == Some(&v.id) {
                    format!(" {}", paint("(HEAD)", "1;32"))
                } else {
                    String::new()
                };
                if *oneline {
                    println!(
                        "{}{} [{}] {} ({}){}",
                        paint(&v.id, "1;36"),
                        act_str,
                        v.meta.branch,
                        v.meta.title,
                        v.meta.dir,
                        lock_str
                    );
                } else {
                    println!(
                        "版本: {}{} [{}] ({}){}",
                        paint(&v.id, "1;36"),
                        act_str,
                        v.meta.branch,
                        v.meta.dir,
                        lock_str
                    );
                    println!("路径: {}", version_abs_path(&ws_path, v));
                    println!("标题: {}", v.meta.title);
                    println!("时间: {}", v.meta.created_at);
                    println!("父级: {:?}", v.meta.parents);
                    if !v.tags.is_empty() {
                        println!("标签: {}", v.tags.join(", "));
                    }
                    if !v.meta.summary.is_empty() {
                        println!("说明: {}", v.meta.summary);
                    }
                    println!();
                }
            }
            Ok(ExitCode::SUCCESS)
        }

        Commands::Tag {
            name,
            target_version,
            delete,
            force,
        } => {
            let ws_path = open_ws(cli)?;

            if let Some(del_name) = delete {
                BranchService::delete_tag(&ws_path, &index_mgr, del_name)?;
                println!("已删除标签 '{}'", del_name);
                return Ok(ExitCode::SUCCESS);
            }

            if let Some(t_name) = name {
                let v_ref = target_version.as_deref().unwrap_or("HEAD");
                let resolved_ver =
                    BranchService::set_tag(&ws_path, &index_mgr, t_name, v_ref, *force)?;
                println!("已为版本 {} 创建标签 '{}'", resolved_ver, paint(t_name, "1;33"));
                return Ok(ExitCode::SUCCESS);
            }

            let index = index_mgr.read_index(&ws_path)?;
            for (t, v) in &index.tags {
                println!("  {} -> {}", paint(t, "1;33"), v);
            }
            Ok(ExitCode::SUCCESS)
        }

        Commands::Lock { target_version } => {
            let ws_path = open_ws(cli)?;
            let v_id = run_lock_action(&ws_path, &index_mgr, target_version.as_deref(), true)?;
            println!("已锁定版本 {} (写入 .lock 软锁)", v_id);
            Ok(ExitCode::SUCCESS)
        }

        Commands::Unlock { target_version } => {
            let ws_path = open_ws(cli)?;
            let v_id = run_lock_action(&ws_path, &index_mgr, target_version.as_deref(), false)?;
            println!("已解除版本 {} 的锁定", v_id);
            Ok(ExitCode::SUCCESS)
        }

        Commands::Metric { action } => {
            let ws_path = open_ws(cli)?;
            match action {
                None => {
                    let index = index_mgr.read_index(&ws_path)?;
                    let Some(md) = index.metric_display.as_ref() else {
                        println!("指标配置: (未配置)");
                        return Ok(ExitCode::SUCCESS);
                    };
                    println!("指标来源: {}", md.source_file);
                    if let Some(mk) = md.match_key.as_deref() {
                        println!("匹配键:   {}", mk);
                    }
                    if md.fields.is_empty() {
                        println!("默认字段: (无)");
                    } else {
                        println!("默认字段:");
                        for f in &md.fields {
                            let label = if f.label.trim().is_empty() { &f.key } else { f.label.trim() };
                            println!("  - {} => {}", f.key, label);
                        }
                    }
                    if let Some(profiles) = md.profiles.as_ref() {
                        for (profile_name, fields) in profiles {
                            println!("分组 [{}]:", profile_name);
                            for f in fields {
                                let label = if f.label.trim().is_empty() { &f.key } else { f.label.trim() };
                                println!("  - {} => {}", f.key, label);
                            }
                        }
                    }
                }
                Some(MetricCommands::Source { path, clear }) => {
                    if *clear {
                        WorkspaceManager::clear_metric_display(&index_mgr, &ws_path)?;
                        println!("已清空指标配置 (metric_display: null)");
                    } else if let Some(raw_path) = path {
                        let md = WorkspaceManager::set_metric_source(&index_mgr, &ws_path, raw_path)?;
                        println!("已设置指标来源: {}", md.source_file);
                    }
                }
                Some(MetricCommands::Match { path, clear }) => {
                    if *clear {
                        let cleared = WorkspaceManager::clear_metric_match(&index_mgr, &ws_path)?;
                        if cleared.is_some() {
                            println!("已清空指标匹配键 (match_key)");
                        } else {
                            println!("当前未配置指标来源，无需清空 match_key");
                        }
                    } else if let Some(raw_key) = path {
                        let md = WorkspaceManager::set_metric_match(&index_mgr, &ws_path, raw_key)?;
                        println!(
                            "已设置指标匹配键: {}",
                            md.match_key.as_deref().unwrap_or("")
                        );
                    }
                }
                Some(MetricCommands::Add {
                    key,
                    label,
                    profile,
                }) => {
                    let (updated, field) = WorkspaceManager::upsert_metric_field(
                        &index_mgr,
                        &ws_path,
                        key,
                        label,
                        profile.as_deref(),
                    )?;
                    let verb = if updated { "已更新" } else { "已添加" };
                    let scope = profile
                        .as_deref()
                        .map(|p| format!("分组 [{}]", p.trim()))
                        .unwrap_or_else(|| "默认字段".to_string());
                    println!("{}{}指标: {} => {}", verb, scope, field.key, field.label);
                }
                Some(MetricCommands::Remove { key, profile }) => {
                    WorkspaceManager::remove_metric_field(
                        &index_mgr,
                        &ws_path,
                        key,
                        profile.as_deref(),
                    )?;
                    let scope = profile
                        .as_deref()
                        .map(|p| format!("分组 [{}]", p.trim()))
                        .unwrap_or_else(|| "默认字段".to_string());
                    println!("已从{}移除指标: {}", scope, key.trim());
                }
                Some(MetricCommands::Compare { versions, all }) => {
                    let index = index_mgr.read_index(&ws_path)?;
                    let target_ids: Vec<String> = if versions.is_empty() {
                        DagEngine::detect_cycle(&index.versions)?;
                        DagEngine::topo_order_ids_desc(&index.versions)
                    } else {
                        versions
                            .iter()
                            .map(|r| IndexManager::resolve_ref(&index, r))
                            .collect::<Result<Vec<_>, _>>()?
                    };
                    let details: Vec<_> = target_ids
                        .iter()
                        .map(|vid| index_mgr.get_version_detail(&ws_path, &index, vid))
                        .collect::<Result<Vec<_>, _>>()?;
                    print_metric_comparison(&details, index.metric_display.as_ref(), *all);
                }
            }
            Ok(ExitCode::SUCCESS)
        }

        Commands::Reindex => {
            let ws_path = open_ws(cli)?;
            let res = WorkspaceManager::reindex_dir(&index_mgr, &ws_path)?;
            println!(
                "自愈完成: 扫描 {} 个磁盘目录，修复/纳入 {} 个节点，清理 {} 条悬空引用",
                res.scanned_count,
                res.fixed_nodes,
                res.cleaned_broken_references.len()
            );
            Ok(ExitCode::SUCCESS)
        }

        Commands::Doctor => {
            let ws_path = open_ws(cli)?;
            let (healthy, issues) = run_doctor(&ws_path, &index_mgr)?;
            if healthy {
                println!("工作区体检通过: 未发现异常 ({})", normalize_abs_path(&ws_path));
                Ok(ExitCode::SUCCESS)
            } else {
                eprintln!("工作区体检发现 {} 个问题:", issues.len());
                for item in &issues {
                    eprintln!(
                        "  [{}] {}",
                        item["kind"].as_str().unwrap_or("issue"),
                        item["message"].as_str().unwrap_or("")
                    );
                }
                Ok(ExitCode::from(1))
            }
        }
    }
}

/// 执行子命令并返回语义化进程退出码（stderr 附带稳定错误码便于排查与脚本判定）
pub fn execute_cli_subcommand(cli: &Cli, cmd: &Commands) -> ExitCode {
    match run_cli_command(cli, cmd) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("{} [{}] {}", paint_err("error:", "1;31"), err.error_code(), err);
            ExitCode::from(err.exit_code())
        }
    }
}
