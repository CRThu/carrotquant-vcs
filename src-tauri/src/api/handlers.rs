use axum::{
    body::Body,
    extract::{Path as AxumPath, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use indexmap::IndexMap;
use serde::Deserialize;
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use walkdir::WalkDir;

use crate::core::backup_engine::BackupEngine;
use crate::core::dag_engine::DagEngine;
use crate::core::diff_engine::DiffEngine;
use crate::core::file_ops;
use crate::core::lock_manager;
use crate::core::sys_launcher::SysLauncher;
use crate::core::trash_manager::TrashManager;
use crate::core::workspace::WorkspaceManager;
use crate::errors::VcsError;
use crate::models::*;

/// AppState 共享上下文
pub struct AppState {
    pub ws_mgr: Arc<WorkspaceManager>,
}

// ---------------- 1. 工作区与拓扑资源 ----------------

pub async fn get_workspace_overview(
    State(state): State<Arc<AppState>>,
) -> Result<Json<WorkspaceOverview>, VcsError> {
    let overview = state.ws_mgr.get_overview()?;
    Ok(Json(overview))
}

pub async fn open_workspace(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<OpenWorkspaceRequest>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let target_path = PathBuf::from(&payload.path);
    let overview = state.ws_mgr.open_workspace(&target_path)?;
    Ok(Json(json!({
        "success": true,
        "workspace": overview
    })))
}

pub async fn close_workspace(
    State(state): State<Arc<AppState>>,
) -> Result<Json<WorkspaceOverview>, VcsError> {
    let overview = state.ws_mgr.close_workspace()?;
    Ok(Json(overview))
}

pub async fn reindex_workspace(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ReindexResponse>, VcsError> {
    let res = state.ws_mgr.reindex()?;
    Ok(Json(res))
}

pub async fn get_recent_workspaces(
    State(_state): State<Arc<AppState>>,
) -> Result<Json<Vec<String>>, VcsError> {
    let cfg = WorkspaceManager::load_global_config().unwrap_or_default();
    Ok(Json(cfg.recent_workspaces))
}

#[derive(Deserialize, Default)]
pub struct DeleteRecentWorkspacesQuery {
    pub path: Option<String>,
    pub clean_invalid: Option<bool>,
}

pub async fn delete_recent_workspaces(
    State(_state): State<Arc<AppState>>,
    Query(params): Query<DeleteRecentWorkspacesQuery>,
) -> Result<Json<Vec<String>>, VcsError> {
    let updated = WorkspaceManager::remove_recent_workspace(
        params.path.as_deref(),
        params.clean_invalid.unwrap_or(false),
    )?;
    Ok(Json(updated))
}

pub async fn health_check() -> Json<serde_json::Value> {
    Json(json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

// ---------------- 2. 分支指针资源 ----------------

#[derive(Deserialize)]
pub struct CreateBranchRequest {
    pub name: String,
    pub base_version: String,
}

#[derive(Deserialize)]
pub struct RenameBranchRequest {
    pub new_name: String,
}

pub async fn get_branches(
    State(state): State<Arc<AppState>>,
) -> Result<Json<IndexMap<String, String>>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let index = state.ws_mgr.index_manager.read_index(&ws_path)?;
    Ok(Json(index.branches))
}

pub async fn create_branch(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateBranchRequest>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let mut index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    if !index.versions.contains_key(&payload.base_version) {
        return Err(VcsError::VersionNotFound(payload.base_version));
    }

    index.branches.insert(payload.name.clone(), payload.base_version);
    index.active_branch = payload.name;
    state.ws_mgr.index_manager.write_index(&ws_path, &index)?;

    Ok(Json(json!({ "success": true })))
}

pub async fn rename_branch(
    State(state): State<Arc<AppState>>,
    AxumPath(old_name): AxumPath<String>,
    Json(payload): Json<RenameBranchRequest>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let mut index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    let target_ver = index
        .branches
        .shift_remove(&old_name)
        .ok_or_else(|| VcsError::BranchNotFound(old_name.clone()))?;

    let new_branch_name = payload.new_name;
    index.branches.insert(new_branch_name.clone(), target_ver);

    if index.active_branch == old_name {
        index.active_branch = new_branch_name.clone();
    }

    // 同步更新属于该分支的 versions 元数据
    for meta in index.versions.values_mut() {
        if meta.branch == old_name {
            meta.branch = new_branch_name.clone();
        }
    }

    state.ws_mgr.index_manager.write_index(&ws_path, &index)?;
    Ok(Json(json!({ "success": true })))
}

pub async fn delete_branch(
    State(state): State<Arc<AppState>>,
    AxumPath(name): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let mut index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    if index.branches.shift_remove(&name).is_none() {
        return Err(VcsError::BranchNotFound(name));
    }

    if index.active_branch == name {
        index.active_branch = "main".to_string();
    }

    state.ws_mgr.index_manager.write_index(&ws_path, &index)?;
    Ok(Json(json!({ "success": true })))
}

// ---------------- 3. 策略版本生命周期 ----------------

#[derive(Deserialize)]
pub struct ListVersionsQuery {
    pub branch: Option<String>,
}

pub async fn list_versions(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListVersionsQuery>,
) -> Result<Json<Vec<VersionDetail>>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    let mut list = Vec::new();
    for ver_id in index.versions.keys() {
        let detail = state.ws_mgr.index_manager.get_version_detail(&ws_path, &index, ver_id)?;
        if let Some(br) = &query.branch {
            if detail.meta.branch != *br {
                continue;
            }
        }
        list.push(detail);
    }

    list.sort_by(|a, b| {
        let num_a = crate::core::index_manager::IndexManager::extract_version_number(&a.id).unwrap_or(0);
        let num_b = crate::core::index_manager::IndexManager::extract_version_number(&b.id).unwrap_or(0);
        num_a.cmp(&num_b)
    });

    Ok(Json(list))
}

pub async fn get_version(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<VersionDetail>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let index = state.ws_mgr.index_manager.read_index(&ws_path)?;
    let detail = state.ws_mgr.index_manager.get_version_detail(&ws_path, &index, &id)?;
    Ok(Json(detail))
}

pub async fn update_version_meta(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
    Json(payload): Json<UpdateVersionRequest>,
) -> Result<Json<VersionDetail>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let mut index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    let meta = index
        .versions
        .get_mut(&id)
        .ok_or_else(|| VcsError::VersionNotFound(id.clone()))?;

    let old_dir_name = if meta.name.is_empty() { &id } else { &meta.name };
    let old_dir = ws_path.join(old_dir_name);

    // 1. 安全防御：若该版本处于锁定保护状态，禁止修改元数据与重命名目录
    if crate::core::lock_manager::is_locked(&old_dir) {
        return Err(VcsError::VersionLocked(id.clone()));
    }

    // 2. 处理物理策略目录原子重命名 (无伪降级，保证强原子性与物理 SSOT)
    if let Some(new_name_raw) = payload.name {
        let new_name = new_name_raw.trim().to_string();
        if !new_name.is_empty() && new_name != meta.name {
            file_ops::validate_version_name(&new_name)?;
            let new_dir = ws_path.join(&new_name);
            if new_dir.exists() {
                return Err(VcsError::InvalidOperation(format!(
                    "工作区中已存在同名目录 '{}'，无法重命名",
                    new_name
                )));
            }
            if old_dir.is_dir() {
                fs::rename(&old_dir, &new_dir).map_err(|e| {
                    VcsError::InvalidOperation(format!(
                        "策略目录重命名失败，目录或内部文件可能正被外部程序占用: {}",
                        e
                    ))
                })?;
            }
            meta.name = new_name;
        }
    }

    if let Some(t) = payload.title {
        meta.title = t;
    }
    if let Some(s) = payload.summary {
        meta.summary = s;
    }

    state.ws_mgr.index_manager.write_index(&ws_path, &index)?;
    let detail = state.ws_mgr.index_manager.get_version_detail(&ws_path, &index, &id)?;
    Ok(Json(detail))
}

pub async fn create_version(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateVersionRequest>,
) -> Result<Json<VersionDetail>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let mut index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    let next_id = state.ws_mgr.index_manager.allocate_next_version_id(&ws_path, &mut index);
    let raw_name = payload.name.trim();
    let final_name = if raw_name.is_empty() {
        format!("strategy_v{}", next_id)
    } else {
        file_ops::validate_version_name(raw_name)?;
        raw_name.to_string()
    };

    let target_dir = ws_path.join(&final_name);
    if target_dir.exists() {
        return Err(VcsError::InvalidOperation(format!(
            "目录 '{}' 已存在，请指定不同的版本名称",
            final_name
        )));
    }

    let new_ver_id = format!("v{}", next_id);

    let final_title = if payload.title.trim().is_empty() {
        format!("未命名版本v{}", next_id)
    } else {
        payload.title.trim().to_string()
    };

    let ignore_rules = file_ops::load_vcsignore(&ws_path);

    let parents = match &payload.parent {
        Some(p_id) if !p_id.is_empty() => {
            if !index.versions.contains_key(p_id) {
                return Err(VcsError::VersionNotFound(p_id.clone()));
            }
            vec![p_id.clone()]
        }
        _ => Vec::new(),
    };

    if payload.is_empty || parents.is_empty() {
        file_ops::create_version_skeleton(&target_dir, &final_title, &payload.summary)?;
    } else {
        let parent_meta = index.versions.get(&parents[0]).unwrap();
        let parent_dir_name = if parent_meta.name.is_empty() {
            &parents[0]
        } else {
            &parent_meta.name
        };
        let parent_dir = ws_path.join(parent_dir_name);
        if parent_dir.is_dir() {
            file_ops::clone_version_dir(&parent_dir, &target_dir, &ignore_rules)?;
        } else {
            file_ops::create_version_skeleton(&target_dir, &final_title, &payload.summary)?;
        }
    }

    let meta = VersionMeta {
        name: final_name,
        parents,
        branch: payload.branch.clone(),
        title: final_title,
        created_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        summary: payload.summary,
    };

    index.versions.insert(new_ver_id.clone(), meta);
    index.branches.insert(payload.branch.clone(), new_ver_id.clone());
    index.active_branch = payload.branch;
    index.active_version = Some(new_ver_id.clone());

    state.ws_mgr.index_manager.write_index(&ws_path, &index)?;
    let detail = state.ws_mgr.index_manager.get_version_detail(&ws_path, &index, &new_ver_id)?;

    Ok(Json(detail))
}

pub async fn merge_versions(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<MergeVersionRequest>,
) -> Result<Json<VersionDetail>, VcsError> {
    if payload.parents.len() < 2 {
        return Err(VcsError::InvalidOperation("Merge 操作至少需要选择 2 个父版本".to_string()));
    }

    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let mut index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    for p in &payload.parents {
        if !index.versions.contains_key(p) {
            return Err(VcsError::VersionNotFound(p.clone()));
        }
    }

    // 自动触发合并前全库快照备份
    let _ = BackupEngine::create_backup(&ws_path, &index.workspace_name, Some("合并前自动快照"));

    let next_id = state.ws_mgr.index_manager.allocate_next_version_id(&ws_path, &mut index);
    let raw_name = payload.name.trim();
    let final_name = if raw_name.is_empty() {
        format!("merge_v{}", next_id)
    } else {
        file_ops::validate_version_name(raw_name)?;
        raw_name.to_string()
    };

    let target_dir = ws_path.join(&final_name);
    if target_dir.exists() {
        return Err(VcsError::InvalidOperation(format!(
            "目录 '{}' 已存在，请指定不同的版本名称",
            final_name
        )));
    }

    let new_ver_id = format!("v{}", next_id);

    let final_title = if payload.title.trim().is_empty() {
        format!("未命名版本v{}", next_id)
    } else {
        payload.title.trim().to_string()
    };

    let ignore_rules = file_ops::load_vcsignore(&ws_path);

    if let Some(seed_id) = &payload.seed_parent {
        let seed_meta = index.versions.get(seed_id);
        let seed_dir_name = seed_meta
            .map(|m| if m.name.is_empty() { seed_id.as_str() } else { m.name.as_str() })
            .unwrap_or(seed_id.as_str());
        let seed_dir = ws_path.join(seed_dir_name);
        if seed_dir.is_dir() {
            file_ops::clone_version_dir(&seed_dir, &target_dir, &ignore_rules)?;
        } else {
            file_ops::create_version_skeleton(&target_dir, &final_title, &payload.summary)?;
        }
    } else {
        file_ops::create_version_skeleton(&target_dir, &final_title, &payload.summary)?;
    }

    let meta = VersionMeta {
        name: final_name,
        parents: payload.parents,
        branch: payload.branch.clone(),
        title: final_title,
        created_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        summary: payload.summary,
    };

    index.versions.insert(new_ver_id.clone(), meta);
    index.branches.insert(payload.branch.clone(), new_ver_id.clone());
    index.active_branch = payload.branch;
    index.active_version = Some(new_ver_id.clone());

    state.ws_mgr.index_manager.write_index(&ws_path, &index)?;
    let detail = state.ws_mgr.index_manager.get_version_detail(&ws_path, &index, &new_ver_id)?;

    Ok(Json(detail))
}

pub async fn delete_version(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let mut index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    let meta = index
        .versions
        .get(&id)
        .cloned()
        .ok_or_else(|| VcsError::VersionNotFound(id.clone()))?;

    let dir_name = if meta.name.is_empty() { &id } else { &meta.name };
    let strategy_dir = ws_path.join(dir_name);
    if lock_manager::is_locked(&strategy_dir) {
        return Err(VcsError::VersionLocked(format!(
            "策略版本 '{}' 已被物理锁定，严禁删除。请先解锁再执行删除",
            id
        )));
    }

    // 1. 自动快照灾备
    let _ = BackupEngine::create_backup(
        &ws_path,
        &index.workspace_name,
        Some(&format!("删除版本 {} 前自动快照", id)),
    );

    // 2. 物理移入回收站
    TrashManager::move_to_trash(&ws_path, &id, &meta)?;

    // 3. 依赖自动清洗与平滑降级
    DagEngine::prune_version(&mut index, &id);

    state.ws_mgr.index_manager.write_index(&ws_path, &index)?;

    Ok(Json(json!({
        "success": true,
        "deleted_version": id
    })))
}

pub async fn activate_version(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let mut index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    let meta = index
        .versions
        .get(&id)
        .ok_or_else(|| VcsError::VersionNotFound(id.clone()))?;

    index.active_version = Some(id);
    index.active_branch = meta.branch.clone();

    state.ws_mgr.index_manager.write_index(&ws_path, &index)?;
    Ok(Json(json!({ "success": true })))
}

// ---------------- 4. 业务标签管理 ----------------

#[derive(Deserialize)]
pub struct SetTagRequest {
    pub name: String,
    pub version_id: String,
}

pub async fn get_tags(
    State(state): State<Arc<AppState>>,
) -> Result<Json<IndexMap<String, String>>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let index = state.ws_mgr.index_manager.read_index(&ws_path)?;
    Ok(Json(index.tags))
}

pub async fn set_tag(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<SetTagRequest>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let mut index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    if !index.versions.contains_key(&payload.version_id) {
        return Err(VcsError::VersionNotFound(payload.version_id));
    }

    index.tags.insert(payload.name, payload.version_id);
    state.ws_mgr.index_manager.write_index(&ws_path, &index)?;
    Ok(Json(json!({ "success": true })))
}

pub async fn delete_tag(
    State(state): State<Arc<AppState>>,
    AxumPath(name): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let mut index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    if index.tags.shift_remove(&name).is_none() {
        return Err(VcsError::TagNotFound(name));
    }

    state.ws_mgr.index_manager.write_index(&ws_path, &index)?;
    Ok(Json(json!({ "success": true })))
}

// ---------------- 5. 差异比对资源 ----------------

#[derive(Deserialize)]
pub struct DiffQuery {
    pub base: String,
    pub target: String,
    pub path: Option<String>,
}

pub async fn get_diff(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DiffQuery>,
) -> Result<Json<DiffResponse>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    let base_dir_name = index
        .versions
        .get(&query.base)
        .map(|m| if m.name.is_empty() { query.base.as_str() } else { m.name.as_str() })
        .unwrap_or(query.base.as_str());

    let target_dir_name = index
        .versions
        .get(&query.target)
        .map(|m| if m.name.is_empty() { query.target.as_str() } else { m.name.as_str() })
        .unwrap_or(query.target.as_str());

    let mut res = DiffEngine::compute_diff(
        &ws_path,
        base_dir_name,
        target_dir_name,
        query.path.as_deref(),
    )?;
    res.base_version = query.base;
    res.target_version = query.target;
    Ok(Json(res))
}

// ---------------- 6. 物理文件与流式直出 ----------------

pub async fn get_version_files(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<VersionFilesResponse>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    let meta = index
        .versions
        .get(&id)
        .ok_or_else(|| VcsError::VersionNotFound(id.clone()))?;

    let dir_name = if meta.name.is_empty() { &id } else { &meta.name };
    let version_dir = ws_path.join(dir_name);

    if !version_dir.is_dir() {
        return Err(VcsError::VersionNotFound(id));
    }

    let ignore_rules = file_ops::load_vcsignore(&ws_path);
    let mut files = Vec::new();

    for entry in WalkDir::new(&version_dir).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            let rel = entry.path().strip_prefix(&version_dir).unwrap();
            if file_ops::is_ignored(rel, &ignore_rules) {
                continue;
            }
            let norm_path = rel.to_string_lossy().replace('\\', "/");
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            let is_binary = DiffEngine::is_binary_file(entry.path());

            files.push(FileNode {
                path: norm_path,
                size,
                is_binary,
            });
        }
    }

    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Json(VersionFilesResponse { files }))
}

#[derive(Deserialize)]
pub struct FileContentQuery {
    pub path: String,
}

pub async fn get_version_file_content(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<FileContentQuery>,
) -> Result<Json<FileContentResponse>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    let meta = index
        .versions
        .get(&id)
        .ok_or_else(|| VcsError::VersionNotFound(id.clone()))?;

    let dir_name = if meta.name.is_empty() { &id } else { &meta.name };
    let clean_rel = file_ops::sanitize_relative_path(&query.path)?;
    let target_file = ws_path.join(dir_name).join(&clean_rel);

    if !target_file.is_file() {
        return Err(VcsError::FileNotFound(format!("{:?}", target_file)));
    }

    let mime_type = mime_guess::from_path(&target_file)
        .first_or_text_plain()
        .to_string();

    let content = fs::read_to_string(&target_file).map_err(|_| {
        VcsError::InvalidOperation("文件包含非 UTF-8 编码或二进制内容，请使用 Raw 流式端点访问".to_string())
    })?;

    Ok(Json(FileContentResponse {
        path: clean_rel.to_string_lossy().replace('\\', "/"),
        content,
        mime_type,
    }))
}

pub async fn stream_version_file_raw(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<FileContentQuery>,
) -> Result<Response, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    let meta = index
        .versions
        .get(&id)
        .ok_or_else(|| VcsError::VersionNotFound(id.clone()))?;

    let dir_name = if meta.name.is_empty() { &id } else { &meta.name };
    let clean_rel = file_ops::sanitize_relative_path(&query.path)?;
    let target_file = ws_path.join(dir_name).join(&clean_rel);

    if !target_file.is_file() {
        return Err(VcsError::FileNotFound(format!("{:?}", target_file)));
    }

    let mime_type = mime_guess::from_path(&target_file)
        .first_or_octet_stream()
        .to_string();

    let data = fs::read(&target_file)?;

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&mime_type).unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );

    Ok((StatusCode::OK, headers, Body::from(data)).into_response())
}

// ---------------- 7. 极简物理锁定资源 ----------------

pub async fn lock_version_endpoint(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    let meta = index
        .versions
        .get(&id)
        .ok_or_else(|| VcsError::VersionNotFound(id.clone()))?;

    let dir_name = if meta.name.is_empty() { &id } else { &meta.name };
    let strategy_dir = ws_path.join(dir_name);
    lock_manager::lock_version(&strategy_dir)?;
    Ok(Json(json!({ "success": true, "version_id": id, "is_locked": true })))
}

pub async fn unlock_version_endpoint(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    let meta = index
        .versions
        .get(&id)
        .ok_or_else(|| VcsError::VersionNotFound(id.clone()))?;

    let dir_name = if meta.name.is_empty() { &id } else { &meta.name };
    let strategy_dir = ws_path.join(dir_name);
    lock_manager::unlock_version(&strategy_dir)?;
    Ok(Json(json!({ "success": true, "version_id": id, "is_locked": false })))
}

pub async fn clear_all_locks_endpoint(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let cleared = lock_manager::clear_all_locks(&ws_path)?;
    Ok(Json(json!({ "success": true, "cleared_locks_count": cleared })))
}

// ---------------- 8. 安全回收站资源 ----------------

pub async fn list_trash_endpoint(
    State(state): State<Arc<AppState>>,
) -> Result<Json<TrashListResponse>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let items = TrashManager::list_trash(&ws_path)?;
    Ok(Json(TrashListResponse { items }))
}

pub async fn restore_trash_endpoint(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let mut index = state.ws_mgr.index_manager.read_index(&ws_path)?;
    let meta = TrashManager::restore_from_trash(&ws_path, &id, &mut index)?;
    state.ws_mgr.index_manager.write_index(&ws_path, &index)?;
    Ok(Json(json!({ "success": true, "restored_version": id, "meta": meta })))
}

pub async fn purge_trash_endpoint(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    TrashManager::purge_trash(&ws_path)?;
    Ok(Json(json!({ "success": true })))
}

// ---------------- 9. 灾备归档资源 ----------------

pub async fn list_backups_endpoint(
    State(state): State<Arc<AppState>>,
) -> Result<Json<BackupListResponse>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let backups = BackupEngine::list_backups(&ws_path)?;
    Ok(Json(BackupListResponse { backups }))
}

pub async fn create_backup_endpoint(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateBackupRequest>,
) -> Result<Json<BackupItem>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let index = state.ws_mgr.index_manager.read_index(&ws_path)?;
    let item = BackupEngine::create_backup(
        &ws_path,
        &index.workspace_name,
        payload.note.as_deref(),
    )?;
    Ok(Json(item))
}

#[derive(Deserialize)]
pub struct RestoreBackupPayload {
    pub filename: Option<String>,
}

pub async fn restore_backup_endpoint(
    State(state): State<Arc<AppState>>,
    AxumPath(filename): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    BackupEngine::restore_backup(&ws_path, &filename)?;
    let _ = state.ws_mgr.reindex();
    Ok(Json(json!({ "success": true, "restored_backup": filename })))
}

// ---------------- 10. 设置与配置资源 ----------------

pub async fn get_global_config_endpoint(
    State(_state): State<Arc<AppState>>,
) -> Result<Json<GlobalConfig>, VcsError> {
    let cfg = WorkspaceManager::load_global_config().unwrap_or_default();
    Ok(Json(cfg))
}

pub async fn update_global_config_endpoint(
    State(_state): State<Arc<AppState>>,
    Json(payload): Json<UpdateGlobalConfigRequest>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let mut cfg = WorkspaceManager::load_global_config().unwrap_or_default();

    if let Some(cmd) = payload.editor_command {
        cfg.editor_command = cmd;
    }
    if let Some(port) = payload.server_port {
        cfg.server_port = port;
    }
    if let Some(th) = payload.theme {
        cfg.theme = th;
    }

    WorkspaceManager::save_global_config(&cfg)?;
    Ok(Json(json!({ "success": true })))
}

#[derive(Deserialize)]
pub struct UpdateWorkspaceConfigRequest {
    pub workspace_name: Option<String>,
    pub metric_display: Option<MetricDisplayConfig>,
}

pub async fn get_workspace_config_endpoint(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let index = state.ws_mgr.index_manager.read_index(&ws_path)?;
    Ok(Json(json!({
        "workspace_name": index.workspace_name,
        "metric_display": index.metric_display,
    })))
}

pub async fn update_workspace_config_endpoint(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<UpdateWorkspaceConfigRequest>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let mut index = state.ws_mgr.index_manager.read_index(&ws_path)?;

    if let Some(name) = payload.workspace_name {
        index.workspace_name = name;
    }
    if let Some(md) = payload.metric_display {
        index.metric_display = Some(md);
    }

    state.ws_mgr.index_manager.write_index(&ws_path, &index)?;
    Ok(Json(json!({ "success": true })))
}

// ---------------- 11. 外部环境、目录浏览与 IDE 联动 ----------------

pub async fn open_system_target_endpoint(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<OpenSystemTargetRequest>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let target_dir = if let Some(ver_id) = payload.version_id {
        let index = state.ws_mgr.index_manager.read_index(&ws_path)?;
        let dir_name = index
            .versions
            .get(&ver_id)
            .map(|m| if m.name.is_empty() { ver_id.as_str() } else { m.name.as_str() })
            .unwrap_or(ver_id.as_str());
        ws_path.join(dir_name)
    } else {
        ws_path
    };

    let global_cfg = WorkspaceManager::load_global_config().unwrap_or_default();

    match payload.target.as_str() {
        "ide" => {
            SysLauncher::open_ide(&global_cfg.editor_command, &target_dir)?;
        }
        "explorer" => {
            SysLauncher::open_explorer(&target_dir)?;
        }
        other => {
            return Err(VcsError::InvalidOperation(format!(
                "未知的外部联动目标 '{}'，仅支持 'ide' 或 'explorer'",
                other
            )));
        }
    }

    Ok(Json(json!({ "success": true })))
}

#[derive(Deserialize)]
pub struct BrowseDirsQuery {
    pub path: Option<String>,
}

pub async fn browse_directories_endpoint(
    Query(query): Query<BrowseDirsQuery>,
) -> Result<Json<BrowseDirsResponse>, VcsError> {
    let drives = get_system_drives();

    let target_path = match query.path.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        Some(p) => {
            let pb = PathBuf::from(p);
            if pb.exists() {
                pb
            } else {
                dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
            }
        }
        None => {
            if let Some(first_drive) = drives.first() {
                PathBuf::from(format!("{}\\", first_drive))
            } else {
                dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
            }
        }
    };

    let canonical_current = target_path
        .canonicalize()
        .unwrap_or_else(|_| target_path.clone());
    let current_str = canonical_current
        .to_string_lossy()
        .replace(r"\\?\", "")
        .replace('\\', "/");

    let parent_path = canonical_current.parent().map(|p| {
        p.to_string_lossy()
            .replace(r"\\?\", "")
            .replace('\\', "/")
    });

    let mut entries = Vec::new();
    if let Ok(dir_entries) = fs::read_dir(&canonical_current) {
        for entry in dir_entries.filter_map(|e| e.ok()) {
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if is_dir {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('$') || name == "System Volume Information" {
                    continue;
                }
                let full_path = entry.path().to_string_lossy().replace(r"\\?\", "").replace('\\', "/");
                entries.push(DirEntryItem {
                    name,
                    path: full_path,
                    is_dir: true,
                });
            }
        }
    }

    entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    Ok(Json(BrowseDirsResponse {
        current_path: current_str,
        parent_path,
        drives,
        entries,
    }))
}

fn get_system_drives() -> Vec<String> {
    #[cfg(windows)]
    {
        let mut drives = Vec::new();
        for c in b'A'..=b'Z' {
            let drive = format!("{}:\\", c as char);
            if Path::new(&drive).exists() {
                drives.push(format!("{}:", c as char));
            }
        }
        drives
    }
    #[cfg(not(windows))]
    {
        vec!["/".to_string()]
    }
}
