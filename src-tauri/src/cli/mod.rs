mod args;
mod doctor;
mod output;

use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub use args::{Cli, Commands, TrashCommands};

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
use crate::models::{version_sort_key, FileChangeStatus, WorkspaceIndex};
use doctor::run_doctor;
use output::{emit, emit_ok, flatten_metrics, normalize_abs_path, version_abs_path, version_detail_json};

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

/// 统一执行锁 / 解锁（持排他锁校验引用存在性）
fn run_lock_action(
    ws_path: &Path,
    index_mgr: &IndexManager,
    target_ref: Option<&str>,
    lock: bool,
) -> Result<String, VcsError> {
    index_mgr.with_workspace_lock(ws_path, || {
        let index: WorkspaceIndex = index_mgr.read_index(ws_path)?;
        let v_id = match target_ref {
            Some(r) => IndexManager::resolve_ref(&index, r)?,
            None => index.active_version.clone().ok_or_else(|| {
                VcsError::InvalidOperation("当前未激活版本，请显式指定目标版本引用".to_string())
            })?,
        };
        let meta = index
            .versions
            .get(&v_id)
            .ok_or_else(|| VcsError::VersionNotFound(v_id.clone()))?;
        let lock_dir = IndexManager::resolve_version_dir(ws_path, &v_id, meta)?;
        if lock {
            lock_manager::lock_version(&lock_dir)?;
        } else {
            lock_manager::unlock_version(&lock_dir)?;
        }
        Ok(v_id)
    })
}

/// 执行常规策略版本控制命令行指令，返回语义化退出码
pub fn run_cli_command(cli: &Cli, cmd: &Commands) -> Result<ExitCode, VcsError> {
    let index_mgr = IndexManager::new();

    match cmd {
        Commands::Server { .. } => Err(VcsError::InvalidOperation(
            "Server 命令由系统入口调度，不在此处执行".to_string(),
        )),

        Commands::Init { path, name } => {
            let target_path = match path {
                Some(p) => p.clone(),
                None => cli
                    .workspace
                    .clone()
                    .unwrap_or(std::env::current_dir().map_err(|e| VcsError::IoError(e.to_string()))?),
            };
            let index =
                WorkspaceManager::init_workspace_dir(&index_mgr, &target_path, name.as_deref())?;

            emit_ok(
                cli.json,
                json!({
                    "workspace_name": index.workspace_name,
                    "workspace_path": normalize_abs_path(&target_path),
                    "active_branch": index.active_branch,
                }),
                &format!(
                    "已成功在 {:?} 初始化策略工作区 [{}]",
                    target_path, index.workspace_name
                ),
            );
            Ok(ExitCode::SUCCESS)
        }

        Commands::Status => {
            let (ws_path, index) = open_ws_index(cli, &index_mgr)?;
            let active_detail = index
                .active_version
                .as_deref()
                .and_then(|v| index_mgr.get_version_detail(&ws_path, &index, v).ok());

            let active_detail_json = match (&active_detail, cli.json) {
                (Some(d), true) => Some(version_detail_json(&ws_path, d)?),
                _ => None,
            };

            emit(
                cli.json,
                json!({
                    "success": true,
                    "workspace_name": index.workspace_name,
                    "workspace_path": normalize_abs_path(&ws_path),
                    "active_branch": index.active_branch,
                    "active_version": index.active_version,
                    "active_detail": active_detail_json,
                    "versions_count": index.versions.len(),
                    "branches": index.branches,
                    "tags": index.tags,
                }),
                || {
                    println!("工作区: {}", index.workspace_name);
                    println!("路径:   {}", normalize_abs_path(&ws_path));
                    println!("当前分支: \x1b[1;32m{}\x1b[0m", index.active_branch);
                    match (&index.active_version, &active_detail) {
                        (_, Some(detail)) => {
                            let lock_badge = if detail.is_locked { " [已锁定]" } else { "" };
                            println!(
                                "当前版本: \x1b[1;36m{}\x1b[0m ({}) - {}{}",
                                detail.id, detail.meta.name, detail.meta.title, lock_badge
                            );
                        }
                        (Some(act), None) => println!("当前版本: {}", act),
                        (None, None) => println!("当前版本: (空)"),
                    }
                    println!("版本总数: {}", index.versions.len());
                },
            );
            Ok(ExitCode::SUCCESS)
        }

        Commands::Show { target_version } => {
            let (ws_path, index) = open_ws_index(cli, &index_mgr)?;
            let target_id = match target_version {
                Some(v) => IndexManager::resolve_ref(&index, v)?,
                None => index.active_version.clone().ok_or_else(|| {
                    VcsError::InvalidOperation("当前工作区尚未激活任何版本，请显式指定版本号".to_string())
                })?,
            };
            let detail = index_mgr.get_version_detail(&ws_path, &index, &target_id)?;
            let abs_path = version_abs_path(&ws_path, &detail);

            let show_json = if cli.json {
                version_detail_json(&ws_path, &detail)?
            } else {
                Value::Null
            };

            emit(cli.json, show_json, || {
                let lock_badge = if detail.is_locked { " [已物理锁定]" } else { "" };
                let active_badge = if detail.is_active { " [当前活跃 HEAD]" } else { "" };
                println!("版本标识: \x1b[1;36m{}\x1b[0m{}{}", detail.id, active_badge, lock_badge);
                println!("物理目录: {} ({})", detail.meta.name, abs_path);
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
            });
            Ok(ExitCode::SUCCESS)
        }

        Commands::Commit {
            message,
            name,
            title,
            from,
            branch,
            empty,
            expect_head,
        } => {
            let (ws_path, index) = open_ws_index(cli, &index_mgr)?;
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
                    expect_head: expect_head.clone(),
                },
            )?;

            emit_ok(
                cli.json,
                json!({ "version": version_detail_json(&ws_path, &detail)? }),
                &format!(
                    "[{}] 提交成功: \x1b[1;36m{}\x1b[0m ({}) - {}\n路径: {}",
                    detail.meta.branch,
                    detail.id,
                    detail.meta.name,
                    detail.meta.title,
                    version_abs_path(&ws_path, &detail)
                ),
            );
            Ok(ExitCode::SUCCESS)
        }

        Commands::Update {
            target,
            name,
            title,
            summary,
        } => {
            if name.is_none() && title.is_none() && summary.is_none() {
                return Err(VcsError::InvalidOperation(
                    "请至少指定一项更新字段: --name / --title / --summary".to_string(),
                ));
            }
            let (ws_path, index) = open_ws_index(cli, &index_mgr)?;
            let ver_id = IndexManager::resolve_ref(&index, target)?;

            let detail = VersionService::update_version_meta(
                &ws_path,
                &index_mgr,
                &ver_id,
                UpdateVersionArgs {
                    name: name.clone(),
                    title: title.clone(),
                    summary: summary.clone(),
                },
            )?;

            emit_ok(
                cli.json,
                json!({ "version": version_detail_json(&ws_path, &detail)? }),
                &format!(
                    "已更新版本 \x1b[1;36m{}\x1b[0m ({}) - {}",
                    detail.id, detail.meta.name, detail.meta.title
                ),
            );
            Ok(ExitCode::SUCCESS)
        }

        Commands::Delete { target } => {
            let (ws_path, index) = open_ws_index(cli, &index_mgr)?;
            let ver_id = IndexManager::resolve_ref(&index, target)?;
            VersionService::delete_version(&ws_path, &index_mgr, &ver_id)?;
            emit_ok(
                cli.json,
                json!({ "deleted_version": ver_id }),
                &format!("已将版本 {} 移入回收站 (.trash/)", ver_id),
            );
            Ok(ExitCode::SUCCESS)
        }

        Commands::Trash { action } => {
            let ws_path = open_ws(cli)?;
            match action.as_ref().unwrap_or(&TrashCommands::List) {
                TrashCommands::List => {
                    let items = TrashManager::list_trash(&ws_path)?;
                    emit(cli.json, json!({ "success": true, "items": items }), || {
                        if items.is_empty() {
                            println!("回收站为空");
                            return;
                        }
                        println!("回收站 (.trash/):");
                        for item in &items {
                            let name = item
                                .original_meta
                                .as_ref()
                                .map(|m| m.name.as_str())
                                .unwrap_or("-");
                            println!("  {} ({}) - 删除于 {}", item.version_id, name, item.deleted_at);
                        }
                    });
                }
                TrashCommands::Restore { version_id } => {
                    let meta = VersionService::restore_version(&ws_path, &index_mgr, version_id)?;
                    let dir_name = IndexManager::version_dir_name(version_id, &meta);
                    emit_ok(
                        cli.json,
                        json!({
                            "restored_version": version_id,
                            "meta": meta,
                            "abs_path": normalize_abs_path(&ws_path.join(dir_name)),
                        }),
                        &format!("已从回收站还原版本 {} ({})", version_id, meta.name),
                    );
                }
                TrashCommands::Purge => {
                    TrashManager::purge_trash(&ws_path)?;
                    emit_ok(cli.json, json!({}), "已清空回收站 (.trash/)");
                }
            }
            Ok(ExitCode::SUCCESS)
        }

        Commands::Checkout {
            target,
            create_branch,
        } => {
            let ws_path = open_ws(cli)?;
            let (act_br, act_ver) = if let Some(new_br) = create_branch {
                BranchService::checkout_new_branch(&ws_path, &index_mgr, new_br, target.as_deref())?
            } else {
                let tgt = target.as_deref().ok_or_else(|| {
                    VcsError::InvalidOperation(
                        "请指定要检出的分支名或版本号 (或使用 -b 创建分支)".to_string(),
                    )
                })?;
                BranchService::checkout(&ws_path, &index_mgr, tgt)?
            };

            emit_ok(
                cli.json,
                json!({ "branch": act_br, "version": act_ver }),
                &format!(
                    "已检出至分支 '\x1b[1;32m{}\x1b[0m' (当前版本: {})",
                    act_br,
                    act_ver.as_deref().unwrap_or("(无)")
                ),
            );
            Ok(ExitCode::SUCCESS)
        }

        Commands::Branch { name, delete, rename } => {
            let ws_path = open_ws(cli)?;

            if let Some(del_name) = delete {
                BranchService::delete_branch(&ws_path, &index_mgr, del_name)?;
                emit_ok(
                    cli.json,
                    json!({ "deleted_branch": del_name }),
                    &format!("已删除分支 '{}'", del_name),
                );
                return Ok(ExitCode::SUCCESS);
            }

            if let Some(args) = rename {
                if args.len() != 2 {
                    return Err(VcsError::InvalidOperation(
                        "branch -m 需要提供旧分支名与新分支名两个参数".to_string(),
                    ));
                }
                BranchService::rename_branch(&ws_path, &index_mgr, &args[0], &args[1])?;
                emit_ok(
                    cli.json,
                    json!({ "old_name": &args[0], "new_name": &args[1] }),
                    &format!("已将分支 '{}' 重命名为 '{}'", args[0], args[1]),
                );
                return Ok(ExitCode::SUCCESS);
            }

            if let Some(new_name) = name {
                BranchService::create_branch(&ws_path, &index_mgr, new_name, None)?;
                emit_ok(
                    cli.json,
                    json!({ "created_branch": new_name }),
                    &format!("已创建新分支 '\x1b[1;32m{}\x1b[0m'", new_name),
                );
                return Ok(ExitCode::SUCCESS);
            }

            let index = index_mgr.read_index(&ws_path)?;
            emit(
                cli.json,
                json!({
                    "success": true,
                    "active_branch": index.active_branch,
                    "branches": index.branches
                }),
                || {
                    for (b_name, b_ver) in &index.branches {
                        if *b_name == index.active_branch {
                            println!("* \x1b[1;32m{}\x1b[0m -> {}", b_name, b_ver);
                        } else {
                            println!("  {} -> {}", b_name, b_ver);
                        }
                    }
                },
            );
            Ok(ExitCode::SUCCESS)
        }

        Commands::Merge {
            target,
            message,
            name,
            seed,
            branch,
            expect_head,
        } => {
            let (ws_path, index) = open_ws_index(cli, &index_mgr)?;
            let current_ver = index.active_version.clone().ok_or_else(|| {
                VcsError::InvalidOperation("当前工作区尚未激活任何版本，无法执行合并".to_string())
            })?;
            let target_ver = IndexManager::resolve_ref(&index, target)?;
            if current_ver == target_ver {
                return Err(VcsError::InvalidOperation("不能将当前版本与自身进行合并".to_string()));
            }

            let target_branch = branch.clone().unwrap_or_else(|| index.active_branch.clone());
            let detail = VersionService::merge_versions(
                &ws_path,
                &index_mgr,
                MergeVersionsArgs {
                    name: name.clone().unwrap_or_default(),
                    title: message.clone(),
                    summary: message.clone(),
                    parents: vec![current_ver, target_ver],
                    branch: target_branch,
                    seed_parent: seed.clone(),
                    expect_head: expect_head.clone(),
                },
            )?;

            emit_ok(
                cli.json,
                json!({ "version": version_detail_json(&ws_path, &detail)? }),
                &format!(
                    "合并完成: \x1b[1;36m{}\x1b[0m ({}) - {}\n路径: {}",
                    detail.id,
                    detail.meta.name,
                    detail.meta.title,
                    version_abs_path(&ws_path, &detail)
                ),
            );
            Ok(ExitCode::SUCCESS)
        }

        Commands::Diff {
            base,
            target,
            path,
            stat,
            changed_only,
            name_only,
            unified,
        } => {
            let (ws_path, index) = open_ws_index(cli, &index_mgr)?;
            let base_id = IndexManager::resolve_ref(&index, base)?;
            let target_id = IndexManager::resolve_ref(&index, target)?;
            let base_dir_name =
                IndexManager::version_dir_name(&base_id, index.versions.get(&base_id).unwrap());
            let target_dir_name =
                IndexManager::version_dir_name(&target_id, index.versions.get(&target_id).unwrap());

            let mut res =
                DiffEngine::compute_diff(&ws_path, base_dir_name, target_dir_name, path.as_deref())?;
            res.base_version = base_id.clone();
            res.target_version = target_id.clone();

            let (mut added, mut modified, mut deleted, mut unchanged) = (0usize, 0usize, 0usize, 0usize);
            for f in &res.changed_files {
                match f.status {
                    FileChangeStatus::Added => added += 1,
                    FileChangeStatus::Modified => modified += 1,
                    FileChangeStatus::Deleted => deleted += 1,
                    FileChangeStatus::Unchanged => unchanged += 1,
                }
            }

            let filtered_files: Vec<_> = if *changed_only || *stat || *name_only {
                res.changed_files
                    .iter()
                    .filter(|f| f.status != FileChangeStatus::Unchanged)
                    .cloned()
                    .collect()
            } else {
                res.changed_files.clone()
            };

            let json_val = if *name_only {
                let paths: Vec<&str> = filtered_files.iter().map(|f| f.path.as_str()).collect();
                json!({ "base_version": base_id, "target_version": target_id, "paths": paths })
            } else if *stat {
                json!({
                    "base_version": base_id,
                    "target_version": target_id,
                    "stats": {
                        "added": added,
                        "modified": modified,
                        "deleted": deleted,
                        "unchanged": unchanged,
                    },
                    "changed_files": filtered_files,
                })
            } else {
                let mut cloned = res.clone();
                cloned.changed_files = filtered_files.clone();
                serde_json::to_value(cloned)?
            };

            emit(cli.json, json_val, || {
                if *name_only {
                    for file in &filtered_files {
                        println!("{}", file.path);
                    }
                } else if *stat {
                    println!(
                        "变动统计 ({} -> {}): +{} ~{} -{} (未变 {})",
                        base_id, target_id, added, modified, deleted, unchanged
                    );
                    for file in &filtered_files {
                        println!("  {:?} {}", file.status, file.path);
                    }
                } else if let Some(fd) = &res.file_diff {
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
                } else {
                    println!("变动文件清单 ({} -> {}):", base_id, target_id);
                    for file in &filtered_files {
                        println!("  {:9?} {}", file.status, file.path);
                    }
                }
            });
            Ok(ExitCode::SUCCESS)
        }

        Commands::Log { limit, oneline } => {
            let (ws_path, index) = open_ws_index(cli, &index_mgr)?;
            let dag = DagEngine::build_dag_graph(&ws_path, &index_mgr, &index)?;

            let mut nodes = dag.nodes;
            nodes.sort_by(|a, b| version_sort_key(&b.id).cmp(&version_sort_key(&a.id)));
            if let Some(l) = limit {
                nodes.truncate(*l);
            }

            let flat: Vec<Value> = if cli.json {
                nodes
                    .iter()
                    .map(|n| {
                        let mut val = version_detail_json(&ws_path, &n.data.version)?;
                        if let Some(obj) = val.as_object_mut() {
                            obj.insert("rank".to_string(), Value::from(n.rank));
                        }
                        Ok(val)
                    })
                    .collect::<Result<Vec<_>, VcsError>>()?
            } else {
                Vec::new()
            };

            emit(cli.json, Value::Array(flat), || {
                for node in &nodes {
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
            });
            Ok(ExitCode::SUCCESS)
        }

        Commands::Compare { versions } => {
            let (ws_path, index) = open_ws_index(cli, &index_mgr)?;
            let target_ids: Vec<String> = if versions.is_empty() {
                let mut ids: Vec<String> = index.versions.keys().cloned().collect();
                ids.sort_by(|a, b| version_sort_key(a).cmp(&version_sort_key(b)));
                ids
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

            let json_val = if cli.json {
                let items: Vec<Value> = details
                    .iter()
                    .map(|d| version_detail_json(&ws_path, d))
                    .collect::<Result<Vec<_>, VcsError>>()?;
                json!({ "success": true, "versions": items })
            } else {
                Value::Null
            };

            emit(cli.json, json_val, || {
                let mut all_keys: Vec<String> = Vec::new();
                let mut per_ver_metrics: Vec<HashMap<String, String>> = Vec::new();
                for d in &details {
                    let mut map = HashMap::new();
                    if let Some(m) = &d.metrics {
                        let mut flat = Vec::new();
                        flatten_metrics("", m, &mut flat);
                        for (k, v) in flat {
                            if !all_keys.contains(&k) {
                                all_keys.push(k.clone());
                            }
                            map.insert(k, v);
                        }
                    }
                    per_ver_metrics.push(map);
                }
                all_keys.sort();

                print!("{:<6} {:<20} {:<16}", "ID", "NAME", "BRANCH");
                for k in &all_keys {
                    print!(" {:<14}", k);
                }
                println!();
                for (d, m) in details.iter().zip(per_ver_metrics.iter()) {
                    print!("{:<6} {:<20} {:<16}", d.id, d.meta.name, d.meta.branch);
                    for k in &all_keys {
                        print!(" {:<14}", m.get(k).map(String::as_str).unwrap_or("-"));
                    }
                    println!();
                }
            });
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
                emit_ok(
                    cli.json,
                    json!({ "deleted_tag": del_name }),
                    &format!("已删除标签 '{}'", del_name),
                );
                return Ok(ExitCode::SUCCESS);
            }

            if let Some(t_name) = name {
                let v_ref = target_version.as_deref().unwrap_or("HEAD");
                let resolved_ver =
                    BranchService::set_tag(&ws_path, &index_mgr, t_name, v_ref, *force)?;
                emit_ok(
                    cli.json,
                    json!({ "tag": t_name, "version": resolved_ver }),
                    &format!("已为版本 {} 创建标签 '\x1b[1;33m{}\x1b[0m'", resolved_ver, t_name),
                );
                return Ok(ExitCode::SUCCESS);
            }

            let index = index_mgr.read_index(&ws_path)?;
            emit(cli.json, json!({ "success": true, "tags": index.tags }), || {
                for (t, v) in &index.tags {
                    println!("  \x1b[1;33m{}\x1b[0m -> {}", t, v);
                }
            });
            Ok(ExitCode::SUCCESS)
        }

        Commands::Lock { target_version } => {
            let ws_path = open_ws(cli)?;
            let v_id = run_lock_action(&ws_path, &index_mgr, target_version.as_deref(), true)?;
            emit_ok(
                cli.json,
                json!({ "locked_version": v_id }),
                &format!("已锁定版本 {} (创建物理 .lock 保护)", v_id),
            );
            Ok(ExitCode::SUCCESS)
        }

        Commands::Unlock { target_version } => {
            let ws_path = open_ws(cli)?;
            let v_id = run_lock_action(&ws_path, &index_mgr, target_version.as_deref(), false)?;
            emit_ok(
                cli.json,
                json!({ "unlocked_version": v_id }),
                &format!("已解除版本 {} 的物理锁定", v_id),
            );
            Ok(ExitCode::SUCCESS)
        }

        Commands::Reindex => {
            let ws_path = open_ws(cli)?;
            let res = WorkspaceManager::reindex_dir(&index_mgr, &ws_path)?;
            emit(cli.json, serde_json::to_value(&res)?, || {
                println!(
                    "自愈完成: 扫描 {} 个磁盘目录，修复/纳入 {} 个节点",
                    res.scanned_count, res.fixed_nodes
                );
            });
            Ok(ExitCode::SUCCESS)
        }

        Commands::Doctor => {
            let ws_path = open_ws(cli)?;
            let (healthy, issues) = run_doctor(&ws_path, &index_mgr)?;
            emit(
                cli.json,
                json!({ "success": true, "healthy": healthy, "issues": issues }),
                || {
                    if healthy {
                        println!("工作区体检通过: 未发现异常 ({})", normalize_abs_path(&ws_path));
                        return;
                    }
                    println!("工作区体检发现 {} 个问题:", issues.len());
                    for item in &issues {
                        println!(
                            "  [{}] {}",
                            item["kind"].as_str().unwrap_or("issue"),
                            item["message"].as_str().unwrap_or("")
                        );
                    }
                },
            );
            Ok(if healthy {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
    }
}

/// 执行子命令并返回语义化进程退出码
pub fn execute_cli_subcommand(cli: &Cli, cmd: &Commands) -> ExitCode {
    match run_cli_command(cli, cmd) {
        Ok(code) => code,
        Err(err) => {
            if cli.json {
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
