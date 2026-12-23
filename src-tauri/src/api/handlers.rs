use axum::{
    extract::{Path as AxumPath, Query, Request, State},
    http::{header, HeaderValue},
    response::{IntoResponse, Response},
    Json,
};
use indexmap::IndexMap;
use serde::Deserialize;
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tower_http::services::ServeFile;

use crate::core::branch_service::BranchService;
use crate::core::diff_engine::DiffEngine;
use crate::core::file_ops;
use crate::core::index_manager::IndexManager;
use crate::core::lock_manager;
use crate::core::trash_manager::TrashManager;
use crate::core::version_service::{
    CreateVersionArgs, MergeVersionsArgs, UpdateVersionArgs, VersionService,
};
use crate::core::workspace::WorkspaceManager;
use crate::errors::VcsError;
use crate::models::*;

const MAX_TEXT_CONTENT_SIZE: u64 = 10 * 1024 * 1024; // 10MB 文本读取上限

/// AppState 共享上下文
pub struct AppState {
    pub ws_mgr: Arc<WorkspaceManager>,
    pub api_token: Option<String>,
}

fn active_ws(state: &AppState) -> Result<PathBuf, VcsError> {
    state.ws_mgr.get_active_workspace_path()
}

fn load_active(state: &AppState) -> Result<(PathBuf, WorkspaceIndex), VcsError> {
    let ws_path = active_ws(state)?;
    let index = state.ws_mgr.index_manager.read_index(&ws_path)?;
    Ok((ws_path, index))
}

fn ok_json() -> Result<Json<serde_json::Value>, VcsError> {
    Ok(Json(json!({ "success": true })))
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
    let cfg = WorkspaceManager::load_global_config()?;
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
    let (_, index) = load_active(&state)?;
    Ok(Json(index.branches))
}

pub async fn create_branch(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateBranchRequest>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = active_ws(&state)?;
    BranchService::create_branch_with_options(
        &ws_path,
        &state.ws_mgr.index_manager,
        &payload.name,
        Some(&payload.base_version),
        true,
    )?;
    ok_json()
}

pub async fn rename_branch(
    State(state): State<Arc<AppState>>,
    AxumPath(old_name): AxumPath<String>,
    Json(payload): Json<RenameBranchRequest>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = active_ws(&state)?;
    BranchService::rename_branch(
        &ws_path,
        &state.ws_mgr.index_manager,
        &old_name,
        &payload.new_name,
    )?;
    ok_json()
}

pub async fn delete_branch(
    State(state): State<Arc<AppState>>,
    AxumPath(name): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = active_ws(&state)?;
    BranchService::delete_branch(&ws_path, &state.ws_mgr.index_manager, &name)?;
    ok_json()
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
    let (ws_path, index) = load_active(&state)?;

    let mut list = Vec::new();
    for ver_id in index.versions.keys() {
        let detail = state
            .ws_mgr
            .index_manager
            .get_version_detail(&ws_path, &index, ver_id)?;
        if let Some(br) = &query.branch {
            if detail.meta.branch != *br {
                continue;
            }
        }
        list.push(detail);
    }

    list.sort_by(|a, b| version_sort_key(&a.id).cmp(&version_sort_key(&b.id)));

    Ok(Json(list))
}

/// 统一在工作区上下文中解析版本引用并校验目录存在
fn resolve_version_entry(
    ws_path: &Path,
    index: &WorkspaceIndex,
    ref_str: &str,
) -> Result<(String, PathBuf), VcsError> {
    let ver_id = IndexManager::resolve_ref(index, ref_str)?;
    let meta = index
        .versions
        .get(&ver_id)
        .ok_or_else(|| VcsError::VersionNotFound(ver_id.clone()))?;
    let ver_dir = IndexManager::resolve_version_dir(ws_path, &ver_id, meta)?;
    Ok((ver_id, ver_dir))
}

pub async fn get_version(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<VersionDetail>, VcsError> {
    let (ws_path, index) = load_active(&state)?;
    let ver_id = IndexManager::resolve_ref(&index, &id)?;
    let detail = state
        .ws_mgr
        .index_manager
        .get_version_detail(&ws_path, &index, &ver_id)?;
    Ok(Json(detail))
}

pub async fn update_version_meta(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
    Json(payload): Json<UpdateVersionRequest>,
) -> Result<Json<VersionDetail>, VcsError> {
    let (ws_path, index) = load_active(&state)?;
    let ver_id = IndexManager::resolve_ref(&index, &id)?;
    let detail = VersionService::update_version_meta(
        &ws_path,
        &state.ws_mgr.index_manager,
        &ver_id,
        UpdateVersionArgs {
            name: payload.name,
            title: payload.title,
            summary: payload.summary,
        },
    )?;
    Ok(Json(detail))
}

pub async fn create_version(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateVersionRequest>,
) -> Result<Json<VersionDetail>, VcsError> {
    let ws_path = active_ws(&state)?;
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
            expect_head: None,
        },
    )?;
    Ok(Json(detail))
}

pub async fn merge_versions(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<MergeVersionRequest>,
) -> Result<Json<VersionDetail>, VcsError> {
    let ws_path = active_ws(&state)?;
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
            expect_head: None,
        },
    )?;
    Ok(Json(detail))
}

pub async fn delete_version(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let (ws_path, index) = load_active(&state)?;
    let ver_id = IndexManager::resolve_ref(&index, &id)?;
    VersionService::delete_version(&ws_path, &state.ws_mgr.index_manager, &ver_id)?;
    Ok(Json(json!({
        "success": true,
        "deleted_version": ver_id
    })))
}

pub async fn activate_version(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let (ws_path, index) = load_active(&state)?;
    let ver_id = IndexManager::resolve_ref(&index, &id)?;
    VersionService::activate_version(&ws_path, &state.ws_mgr.index_manager, &ver_id)?;
    Ok(Json(json!({ "success": true, "version_id": ver_id })))
}

// ---------------- 4. 业务标签管理 ----------------

#[derive(Deserialize)]
pub struct SetTagRequest {
    pub name: String,
    pub version_id: String,
    #[serde(default)]
    pub force: bool,
}

pub async fn get_tags(
    State(state): State<Arc<AppState>>,
) -> Result<Json<IndexMap<String, String>>, VcsError> {
    let (_, index) = load_active(&state)?;
    Ok(Json(index.tags))
}

pub async fn set_tag(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<SetTagRequest>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = active_ws(&state)?;
    BranchService::set_tag(
        &ws_path,
        &state.ws_mgr.index_manager,
        &payload.name,
        &payload.version_id,
        payload.force,
    )?;
    ok_json()
}

pub async fn delete_tag(
    State(state): State<Arc<AppState>>,
    AxumPath(name): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = active_ws(&state)?;
    BranchService::delete_tag(&ws_path, &state.ws_mgr.index_manager, &name)?;
    ok_json()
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
    let (ws_path, index) = load_active(&state)?;

    let base_id = IndexManager::resolve_ref(&index, &query.base)?;
    let target_id = IndexManager::resolve_ref(&index, &query.target)?;
    let base_meta = index.versions.get(&base_id).unwrap();
    let target_meta = index.versions.get(&target_id).unwrap();

    let base_dir_name = IndexManager::version_dir_name(&base_id, base_meta);
    let target_dir_name = IndexManager::version_dir_name(&target_id, target_meta);

    let mut res = DiffEngine::compute_diff(
        &ws_path,
        base_dir_name,
        target_dir_name,
        query.path.as_deref(),
    )?;
    res.base_version = base_id;
    res.target_version = target_id;
    Ok(Json(res))
}

// ---------------- 6. 物理文件与流式直出 ----------------

pub async fn get_version_files(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<VersionFilesResponse>, VcsError> {
    let (ws_path, index) = load_active(&state)?;
    let (ver_id, version_dir) = resolve_version_entry(&ws_path, &index, &id)?;

    if !version_dir.is_dir() {
        return Err(VcsError::VersionNotFound(ver_id));
    }

    let ignore_matcher = file_ops::load_vcsignore(&ws_path);
    let mut files = Vec::new();

    for item in file_ops::walk_version_entries(&version_dir, &ignore_matcher, true) {
        let (entry, rel) = item?;
        if entry.file_type().is_file() {
            let norm_path = rel.to_string_lossy().replace('\\', "/");
            let size = entry
                .metadata()
                .map_err(|e| VcsError::IoError(e.to_string()))?
                .len();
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
    let (ws_path, index) = load_active(&state)?;
    let (_, version_dir) = resolve_version_entry(&ws_path, &index, &id)?;
    let target_file = file_ops::resolve_safe_child(&version_dir, &query.path)?;

    if !target_file.is_file() {
        return Err(VcsError::FileNotFound(format!("{:?}", target_file)));
    }

    let size = fs::metadata(&target_file)?.len();
    if size > MAX_TEXT_CONTENT_SIZE {
        return Err(VcsError::InvalidOperation(format!(
            "文件超出 {}MB 文本读取上限，请使用 Raw 流式端点访问",
            MAX_TEXT_CONTENT_SIZE / (1024 * 1024)
        )));
    }

    let clean_rel = file_ops::sanitize_relative_path(&query.path)?;
    let mime_type = mime_guess::from_path(&target_file)
        .first_or_text_plain()
        .to_string();

    let content = fs::read_to_string(&target_file).map_err(|_| {
        VcsError::InvalidOperation(
            "文件包含非 UTF-8 编码或二进制内容，请使用 Raw 流式端点访问".to_string(),
        )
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
    req: Request,
) -> Result<Response, VcsError> {
    let (ws_path, index) = load_active(&state)?;
    let (_, version_dir) = resolve_version_entry(&ws_path, &index, &id)?;
    let target_file = file_ops::resolve_safe_child(&version_dir, &query.path)?;

    if !target_file.is_file() {
        return Err(VcsError::FileNotFound(format!("{:?}", target_file)));
    }

    let mime_type = mime_guess::from_path(&target_file)
        .first_or_octet_stream()
        .to_string();

    // 使用 tower_http::services::ServeFile 实现真正的分块流式输出
    let mut res = ServeFile::new(&target_file)
        .try_call(req)
        .await
        .map_err(|e| VcsError::IoError(format!("流式读取文件失败: {}", e)))?
        .into_response();

    let headers = res.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&mime_type)
            .unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    // 禁止外链跳转时通过 Referer 泄露 URL 中的 ?token= 参数
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    // 针对 HTML / SVG 产物强制封锁外连与表单提交，防止沙箱内脚本访问本地未鉴权 API
    if mime_type.starts_with("text/html") || mime_type.starts_with("image/svg+xml") {
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("connect-src 'none'; form-action 'none'; base-uri 'none'"),
        );
    }

    Ok(res)
}

// ---------------- 7. 极简物理锁定资源 ----------------

pub async fn lock_version_endpoint(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = active_ws(&state)?;
    let ver_id = state.ws_mgr.index_manager.with_workspace_lock(&ws_path, || {
        let index = state.ws_mgr.index_manager.read_index(&ws_path)?;
        let (ver_id, strategy_dir) = resolve_version_entry(&ws_path, &index, &id)?;
        lock_manager::lock_version(&strategy_dir)?;
        Ok(ver_id)
    })?;
    Ok(Json(json!({ "success": true, "version_id": ver_id, "is_locked": true })))
}

pub async fn unlock_version_endpoint(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = active_ws(&state)?;
    let ver_id = state.ws_mgr.index_manager.with_workspace_lock(&ws_path, || {
        let index = state.ws_mgr.index_manager.read_index(&ws_path)?;
        let (ver_id, strategy_dir) = resolve_version_entry(&ws_path, &index, &id)?;
        lock_manager::unlock_version(&strategy_dir)?;
        Ok(ver_id)
    })?;
    Ok(Json(json!({ "success": true, "version_id": ver_id, "is_locked": false })))
}

pub async fn clear_all_locks_endpoint(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = active_ws(&state)?;
    let cleared = state.ws_mgr.index_manager.with_workspace_lock(&ws_path, || {
        let index = state.ws_mgr.index_manager.read_index(&ws_path)?;
        lock_manager::clear_all_locks(&ws_path, &index)
    })?;
    Ok(Json(json!({ "success": true, "cleared_locks_count": cleared })))
}

// ---------------- 8. 安全回收站资源 ----------------

pub async fn list_trash_endpoint(
    State(state): State<Arc<AppState>>,
) -> Result<Json<TrashListResponse>, VcsError> {
    let ws_path = active_ws(&state)?;
    let items = TrashManager::list_trash(&ws_path)?;
    Ok(Json(TrashListResponse { items }))
}

pub async fn restore_trash_endpoint(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = active_ws(&state)?;
    let meta = VersionService::restore_version(&ws_path, &state.ws_mgr.index_manager, &id)?;
    Ok(Json(json!({ "success": true, "restored_version": id, "meta": meta })))
}

pub async fn purge_trash_endpoint(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = active_ws(&state)?;
    TrashManager::purge_trash(&ws_path)?;
    ok_json()
}

// ---------------- 9. 设置与配置资源 ----------------

pub async fn get_global_config_endpoint(
    State(_state): State<Arc<AppState>>,
) -> Result<Json<GlobalConfig>, VcsError> {
    let cfg = WorkspaceManager::load_global_config()?;
    Ok(Json(cfg))
}

pub async fn update_global_config_endpoint(
    State(_state): State<Arc<AppState>>,
    Json(payload): Json<UpdateGlobalConfigRequest>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let mut cfg = WorkspaceManager::load_global_config()?;

    if let Some(port) = payload.server_port {
        cfg.server_port = port;
    }

    WorkspaceManager::save_global_config(&cfg)?;
    ok_json()
}

#[derive(Deserialize)]
pub struct UpdateWorkspaceConfigRequest {
    pub workspace_name: Option<String>,
    pub metric_display: Option<MetricDisplayConfig>,
}

pub async fn get_workspace_config_endpoint(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let (_, index) = load_active(&state)?;
    Ok(Json(json!({
        "workspace_name": index.workspace_name,
        "metric_display": index.metric_display,
    })))
}

pub async fn update_workspace_config_endpoint(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<UpdateWorkspaceConfigRequest>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = active_ws(&state)?;

    if let Some(md) = &payload.metric_display {
        let source = md.source_file.trim();
        if !source.is_empty() {
            file_ops::sanitize_relative_path(source)?;
        }
    }

    if let Some(name) = payload.workspace_name.as_deref() {
        if name.trim().is_empty() {
            return Err(VcsError::InvalidOperation("工作区名称不能为空".to_string()));
        }
    }

    state.ws_mgr.index_manager.mutate_index(&ws_path, |index| {
        if let Some(name) = payload.workspace_name {
            index.workspace_name = name.trim().to_string();
        }
        if let Some(md) = payload.metric_display {
            index.metric_display = Some(md);
        }
        Ok(())
    })?;

    ok_json()
}
