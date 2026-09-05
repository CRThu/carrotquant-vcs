use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use thiserror::Error;

/// CarrotQuant VCS 强类型统一业务错误定义
#[derive(Debug, Error)]
pub enum VcsError {
    #[error("工作区未打开或不存在: {0}")]
    WorkspaceNotFound(String),

    #[error("策略版本不存在: {0}")]
    VersionNotFound(String),

    #[error("策略版本已被物理锁定: {0}")]
    VersionLocked(String),

    #[error("策略版本已存在: {0}")]
    VersionAlreadyExists(String),

    #[error("版本名称不合法（仅允许英文字母、数字、下划线及短横线）: {0}")]
    InvalidVersionName(String),

    #[error("非法路径访问与穿越拦截: {0}")]
    PathTraversal(String),

    #[error("DAG 演进图中检测到环路依赖: {0}")]
    CycleDetected(String),

    #[error("分支不存在: {0}")]
    BranchNotFound(String),

    #[error("业务标签不存在: {0}")]
    TagNotFound(String),

    #[error("文件未找到: {0}")]
    FileNotFound(String),

    #[error("回收站中未找到指定版本: {0}")]
    TrashItemNotFound(String),

    #[error("灾备备份包不存在: {0}")]
    BackupNotFound(String),

    #[error("物理文件系统 IO 错误: {0}")]
    IoError(String),

    #[error("YAML 索引解析或序列化错误: {0}")]
    YamlError(String),

    #[error("JSON 解析错误: {0}")]
    JsonError(String),

    #[error("ZIP 归档处理错误: {0}")]
    ZipError(String),

    #[error("非法操作或业务约束冲突: {0}")]
    InvalidOperation(String),
}

impl VcsError {
    /// 获取业务错误标识码
    pub fn error_code(&self) -> &'static str {
        match self {
            VcsError::WorkspaceNotFound(_) => "WORKSPACE_NOT_FOUND",
            VcsError::VersionNotFound(_) => "VERSION_NOT_FOUND",
            VcsError::VersionLocked(_) => "VERSION_LOCKED",
            VcsError::VersionAlreadyExists(_) => "VERSION_ALREADY_EXISTS",
            VcsError::InvalidVersionName(_) => "INVALID_VERSION_NAME",
            VcsError::PathTraversal(_) => "PATH_TRAVERSAL_FORBIDDEN",
            VcsError::CycleDetected(_) => "DAG_CYCLE_DETECTED",
            VcsError::BranchNotFound(_) => "BRANCH_NOT_FOUND",
            VcsError::TagNotFound(_) => "TAG_NOT_FOUND",
            VcsError::FileNotFound(_) => "FILE_NOT_FOUND",
            VcsError::TrashItemNotFound(_) => "TRASH_ITEM_NOT_FOUND",
            VcsError::BackupNotFound(_) => "BACKUP_NOT_FOUND",
            VcsError::IoError(_) => "IO_ERROR",
            VcsError::YamlError(_) => "YAML_PARSE_ERROR",
            VcsError::JsonError(_) => "JSON_PARSE_ERROR",
            VcsError::ZipError(_) => "ZIP_ERROR",
            VcsError::InvalidOperation(_) => "INVALID_OPERATION",
        }
    }
}

impl From<std::io::Error> for VcsError {
    fn from(err: std::io::Error) -> Self {
        VcsError::IoError(err.to_string())
    }
}

impl From<serde_yaml::Error> for VcsError {
    fn from(err: serde_yaml::Error) -> Self {
        VcsError::YamlError(err.to_string())
    }
}

impl From<serde_json::Error> for VcsError {
    fn from(err: serde_json::Error) -> Self {
        VcsError::JsonError(err.to_string())
    }
}

impl From<zip::result::ZipError> for VcsError {
    fn from(err: zip::result::ZipError) -> Self {
        VcsError::ZipError(err.to_string())
    }
}

impl IntoResponse for VcsError {
    fn into_response(self) -> Response {
        let (status, code) = match &self {
            VcsError::WorkspaceNotFound(_) => (StatusCode::NOT_FOUND, "WORKSPACE_NOT_FOUND"),
            VcsError::VersionNotFound(_) => (StatusCode::NOT_FOUND, "VERSION_NOT_FOUND"),
            VcsError::VersionLocked(_) => (StatusCode::FORBIDDEN, "VERSION_LOCKED"),
            VcsError::VersionAlreadyExists(_) => (StatusCode::CONFLICT, "VERSION_ALREADY_EXISTS"),
            VcsError::InvalidVersionName(_) => (StatusCode::BAD_REQUEST, "INVALID_VERSION_NAME"),
            VcsError::PathTraversal(_) => (StatusCode::BAD_REQUEST, "PATH_TRAVERSAL_FORBIDDEN"),
            VcsError::CycleDetected(_) => (StatusCode::BAD_REQUEST, "DAG_CYCLE_DETECTED"),
            VcsError::BranchNotFound(_) => (StatusCode::NOT_FOUND, "BRANCH_NOT_FOUND"),
            VcsError::TagNotFound(_) => (StatusCode::NOT_FOUND, "TAG_NOT_FOUND"),
            VcsError::FileNotFound(_) => (StatusCode::NOT_FOUND, "FILE_NOT_FOUND"),
            VcsError::TrashItemNotFound(_) => (StatusCode::NOT_FOUND, "TRASH_ITEM_NOT_FOUND"),
            VcsError::BackupNotFound(_) => (StatusCode::NOT_FOUND, "BACKUP_NOT_FOUND"),
            VcsError::IoError(_) => (StatusCode::INTERNAL_SERVER_ERROR, "IO_ERROR"),
            VcsError::YamlError(_) => (StatusCode::BAD_REQUEST, "YAML_PARSE_ERROR"),
            VcsError::JsonError(_) => (StatusCode::BAD_REQUEST, "JSON_PARSE_ERROR"),
            VcsError::ZipError(_) => (StatusCode::INTERNAL_SERVER_ERROR, "ZIP_ERROR"),
            VcsError::InvalidOperation(_) => (StatusCode::BAD_REQUEST, "INVALID_OPERATION"),
        };

        let body = Json(json!({
            "error": self.to_string(),
            "code": code,
        }));

        (status, body).into_response()
    }
}
