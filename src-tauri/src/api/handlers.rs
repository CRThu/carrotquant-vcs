use axum::{
    extract::{Extension, Path as AxumPath, Query, Request, State},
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
use crate::core::dag_engine::DagEngine;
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

/// 为已通过 Bearer 校验的浏览器端下发只读 HttpOnly 预览 Cookie（仅放行 GET/HEAD /files/raw，与主 Token 隔离）
pub async fn create_session(
    Extension(preview_secret): Extension<super::routes::PreviewSecret>,
) -> Result<Response, VcsError> {
    let mut res = Json(json!({ "success": true })).into_response();
    if let Some(secret) = preview_secret.0.as_deref() {
        let cookie_val = format!(
            "{}={}; HttpOnly; SameSite=Strict; Path=/api/v1/versions",
            super::routes::SESSION_COOKIE_NAME,
            secret
        );
        let hdr = HeaderValue::from_str(&cookie_val)
            .map_err(|e| VcsError::IoError(format!("构建会话 Cookie 失败: {}", e)))?;
        res.headers_mut().insert(header::SET_COOKIE, hdr);
    }
    Ok(res)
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
    let trimmed_path = match params.path.as_deref() {
        Some(raw_p) => {
            let t = raw_p.trim();
            if t.is_empty() {
                return Err(VcsError::InvalidOperation("path 查询参数不能为空".to_string()));
            }
            Some(t)
        }
        None => None,
    };
    let updated = WorkspaceManager::remove_recent_workspace(
        trimmed_path,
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
) -> Result<Json<IndexMap<String, Option<String>>>, VcsError> {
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
        false,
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

// ---------------- 3. 版本生命周期 ----------------

#[derive(Deserialize)]
pub struct ListVersionsQuery {
    pub branch: Option<String>,
}

pub async fn list_versions(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListVersionsQuery>,
) -> Result<Json<Vec<VersionDetail>>, VcsError> {
    let (ws_path, index) = load_active(&state)?;
    DagEngine::detect_cycle(&index.versions)?;
    let branch_filter = match query.branch.as_deref() {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Err(VcsError::InvalidOperation(
                    "branch 查询参数不能为空".to_string(),
                ));
            }
            Some(trimmed)
        }
        None => None,
    };

    let mut list = Vec::new();
    for (ver_id, meta) in &index.versions {
        // 先按分支过滤，避免对未匹配版本执行冗余 .lock / 指标文件磁盘读取
        if let Some(br) = branch_filter {
            if meta.branch != br {
                continue;
            }
        }
        let detail = state
            .ws_mgr
            .index_manager
            .get_version_detail(&ws_path, &index, ver_id)?;
        list.push(detail);
    }

    let order: std::collections::HashMap<String, usize> =
        DagEngine::topo_order_ids_desc(&index.versions)
            .into_iter()
            .enumerate()
            .map(|(i, id)| (id, i))
            .collect();
    list.sort_by(|a, b| {
        order
            .get(&a.id)
            .copied()
            .unwrap_or(usize::MAX)
            .cmp(&order.get(&b.id).copied().unwrap_or(usize::MAX))
            .then_with(|| version_sort_key(&b.id).cmp(&version_sort_key(&a.id)))
    });

    Ok(Json(list))
}

pub async fn get_random_version_name(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let (ws_path, index) = load_active(&state)?;
    let name = file_ops::generate_unique_version_name(&ws_path, &index)?;
    Ok(Json(json!({ "name": name })))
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
    let ws_path = active_ws(&state)?;
    let detail = VersionService::update_version_meta(
        &ws_path,
        &state.ws_mgr.index_manager,
        &id,
        UpdateVersionArgs {
            dir: payload.dir,
            branch: payload.branch,
            parents: payload.parents,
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
            dir: payload.dir,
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
            dir: payload.dir,
            title: payload.title,
            summary: payload.summary,
            parents: payload.parents,
            branch: payload.branch,
            base_parent: payload.base_parent,
            expect_head: None,
        },
    )?;
    Ok(Json(detail))
}

#[derive(Deserialize, Default)]
pub struct DeleteVersionQuery {
    pub head: Option<String>,
}

pub async fn delete_version(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<DeleteVersionQuery>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = active_ws(&state)?;
    let ver_id = VersionService::delete_version(
        &ws_path,
        &state.ws_mgr.index_manager,
        &id,
        query.head.as_deref(),
    )?;
    Ok(Json(json!({
        "success": true,
        "deleted_version": ver_id
    })))
}

pub async fn activate_version(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = active_ws(&state)?;
    let ver_id = VersionService::activate_version(&ws_path, &state.ws_mgr.index_manager, &id)?;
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
    let res = DiffEngine::compute_diff_for_refs(
        &ws_path,
        &index,
        &query.base,
        &query.target,
        query.path.as_deref(),
    )?;
    Ok(Json(res))
}

// ---------------- 6. 物理文件与流式直出 ----------------

pub async fn get_version_files(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<VersionFilesResponse>, VcsError> {
    let (ws_path, index) = load_active(&state)?;
    let (ver_id, version_dir) = IndexManager::resolve_version_entry(&ws_path, &index, &id)?;

    if !version_dir.is_dir() {
        return Err(VcsError::VersionNotFound(ver_id));
    }

    let ignore_matcher = file_ops::load_vcsignore(&ws_path);
    let collected = file_ops::collect_dir_files(&version_dir, &ignore_matcher, true)?;
    let files = collected
        .into_iter()
        .map(|(path, (full_path, size))| FileNode {
            path,
            size,
            is_binary: DiffEngine::is_binary_file(&full_path),
        })
        .collect();

    Ok(Json(VersionFilesResponse { files }))
}

#[derive(Deserialize)]
pub struct FileContentQuery {
    pub path: String,
}

/// 单点校验并定位可外部读取的版本内文件（复用 file_ops，拦截穿越/内部文件/大小写/symlink 绕过）
fn resolve_readable_version_file(
    ws_path: &Path,
    index: &WorkspaceIndex,
    version_ref: &str,
    raw_path: &str,
) -> Result<(PathBuf, PathBuf), VcsError> {
    let (_, version_dir) = IndexManager::resolve_version_entry(ws_path, index, version_ref)?;
    let (clean_rel, target_file) = file_ops::resolve_readable_file(&version_dir, raw_path, true)?;
    if !target_file.is_file() {
        return Err(VcsError::FileNotFound(format!("{:?}", target_file)));
    }
    Ok((clean_rel, target_file))
}

pub async fn get_version_file_content(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<FileContentQuery>,
) -> Result<Json<FileContentResponse>, VcsError> {
    let (ws_path, index) = load_active(&state)?;
    let (clean_rel, target_file) =
        resolve_readable_version_file(&ws_path, &index, &id, &query.path)?;

    let size = fs::metadata(&target_file)?.len();
    if size > file_ops::MAX_TEXT_FILE_SIZE {
        return Err(VcsError::InvalidOperation(format!(
            "文件超出 {}MB 文本读取上限，请使用 Raw 流式端点访问",
            file_ops::MAX_TEXT_FILE_SIZE / (1024 * 1024)
        )));
    }

    let mime_type = mime_guess::from_path(&target_file)
        .first_or_text_plain()
        .to_string();

    let content = fs::read_to_string(&target_file).map_err(|_| {
        VcsError::InvalidOperation(
            "文件包含非 UTF-8 编码或二进制内容，请使用 Raw 流式端点访问".to_string(),
        )
    })?;

    Ok(Json(FileContentResponse {
        path: file_ops::normalize_path_str(&clean_rel),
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
    let (_, target_file) = resolve_readable_version_file(&ws_path, &index, &id, &query.path)?;

    let mime_type = mime_guess::from_path(&target_file)
        .first_or_octet_stream()
        .to_string();

    // 使用 tower_http::services::ServeFile 实现真正的分块流式输出
    let mut res = ServeFile::new(&target_file)
        .try_call(req)
        .await
        .map_err(|e| VcsError::IoError(format!("流式读取文件失败: {}", e)))?
        .into_response();

    let is_success = res.status().is_success();
    let headers = res.headers_mut();
    if is_success {
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_str(&mime_type)
                .unwrap_or(HeaderValue::from_static("application/octet-stream")),
        );
    }
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    // 针对 HTML / XHTML / XML / SVG / *+xml 施加单一严格沙箱 CSP（无 URL Token + HttpOnly Cookie）
    let mime_base = mime_type
        .split(';')
        .next()
        .unwrap_or(&mime_type)
        .trim()
        .to_ascii_lowercase();
    if mime_base == "text/html"
        || mime_base == "application/xhtml+xml"
        || mime_base == "text/xml"
        || mime_base == "application/xml"
        || mime_base == "image/svg+xml"
        || mime_base.ends_with("+xml")
    {
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; connect-src 'none'; form-action 'none'; base-uri 'none'",
            ),
        );
    }

    Ok(res)
}

// ---------------- 7. 软锁资源 ----------------

pub async fn lock_version_endpoint(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = active_ws(&state)?;
    let ver_id =
        lock_manager::set_lock_by_ref(&ws_path, &state.ws_mgr.index_manager, &id, true)?;
    Ok(Json(json!({ "success": true, "version_id": ver_id, "is_locked": true })))
}

pub async fn unlock_version_endpoint(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = active_ws(&state)?;
    let ver_id =
        lock_manager::set_lock_by_ref(&ws_path, &state.ws_mgr.index_manager, &id, false)?;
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
    let items = state
        .ws_mgr
        .index_manager
        .with_workspace_lock(&ws_path, || TrashManager::list_trash(&ws_path))?;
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
    state
        .ws_mgr
        .index_manager
        .with_workspace_lock(&ws_path, || TrashManager::purge_trash(&ws_path))?;
    ok_json()
}

// ---------------- 9. 设置与配置资源 ----------------

fn deserialize_optional_nullable<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    Ok(Some(Option::deserialize(deserializer)?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateWorkspaceConfigRequest {
    pub name: Option<String>,
    /// 缺失保持不变；显式传 null 清空回 None；传对象校验后覆写
    #[serde(default, deserialize_with = "deserialize_optional_nullable")]
    pub metric_display: Option<Option<MetricDisplayConfig>>,
}

pub async fn get_workspace_config_endpoint(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let (_, index) = load_active(&state)?;
    Ok(Json(json!({
        "name": index.name,
        "metric_display": index.metric_display,
    })))
}

pub async fn update_workspace_config_endpoint(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<UpdateWorkspaceConfigRequest>,
) -> Result<Json<serde_json::Value>, VcsError> {
    let ws_path = active_ws(&state)?;

    let normalized_md = match payload.metric_display {
        Some(Some(md)) => Some(Some(WorkspaceManager::normalize_metric_display(md)?)),
        Some(None) => Some(None),
        None => None,
    };

    if let Some(name) = payload.name.as_deref() {
        if name.trim().is_empty() {
            return Err(VcsError::InvalidOperation("工作区名称不能为空".to_string()));
        }
    }

    state.ws_mgr.index_manager.mutate_index(&ws_path, |index| {
        if let Some(name) = payload.name {
            index.name = name.trim().to_string();
        }
        if let Some(md_opt) = normalized_md {
            index.metric_display = md_opt;
        }
        Ok(())
    })?;

    ok_json()
}
