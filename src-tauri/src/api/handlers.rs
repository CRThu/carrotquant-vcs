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
use crate::core::branch_service::BranchService;
use crate::core::diff_engine::DiffEngine;
use crate::core::file_ops;
use crate::core::lock_manager;
use crate::core::sys_launcher::SysLauncher;
use crate::core::trash_manager::TrashManager;
use crate::core::version_service::{CreateVersionArgs, MergeVersionsArgs, VersionService};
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
    BranchService::create_branch(
        &ws_path,
        &state.ws_mgr.index_manager,
        &payload.name,
        Some(&payload.base_version),
    )?;

    // 保持与原有 API 语义一致：创建新分支后同时设为活跃分支
    let mut index = state.ws_mgr.index_manager.read_index(&ws_path)?;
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
    BranchService::rename_branch(
        &ws_path,
        &state.ws_mgr.index_manager,
        &old_name,
        &payload.new_name,
    )?;
    Ok(Json(json!({ "success": true })))
}

pub async fn delete_branch(
    State(state): State<Arc<AppState>>,
    AxumPath(name): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    BranchService::delete_branch(&ws_path, &state.ws_mgr.index_manager, &name)?;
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
    let detail = VersionService::create_version(
        &ws_path,
        &state.ws_mgr.index_manager,
        CreateVersionArgs {
            name: payload.name,
            title: payload.title,
            summary: payload.summary,
            parent: payload.parent,
            branch: payload.branch,
            is_empty: payload.is_empty,
        },
    )?;
    Ok(Json(detail))
}

pub async fn merge_versions(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<MergeVersionRequest>,
) -> Result<Json<VersionDetail>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    let detail = VersionService::merge_versions(
        &ws_path,
        &state.ws_mgr.index_manager,
        MergeVersionsArgs {
            name: payload.name,
            title: payload.title,
            summary: payload.summary,
            parents: payload.parents,
            branch: payload.branch,
            seed_parent: payload.seed_parent,
        },
    )?;
    Ok(Json(detail))
}

pub async fn delete_version(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    VersionService::delete_version(&ws_path, &state.ws_mgr.index_manager, &id)?;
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
    VersionService::activate_version(&ws_path, &state.ws_mgr.index_manager, &id)?;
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
    BranchService::set_tag(
        &ws_path,
        &state.ws_mgr.index_manager,
        &payload.name,
        &payload.version_id,
    )?;
    Ok(Json(json!({ "success": true })))
}

pub async fn delete_tag(
    State(state): State<Arc<AppState>>,
    AxumPath(name): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = state.ws_mgr.get_active_workspace_path()?;
    BranchService::delete_tag(&ws_path, &state.ws_mgr.index_manager, &name)?;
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
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    // 针对 HTML / SVG 产物强制封锁外连与表单提交，防止沙箱内脚本访问本地未鉴权 API（如 127.0.0.1:28888）
    if mime_type.starts_with("text/html") || mime_type.starts_with("image/svg+xml") {
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("connect-src 'none'; form-action 'none'; base-uri 'none'"),
        );
    }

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
