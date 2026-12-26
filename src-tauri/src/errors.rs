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

    #[error("版本不存在: {0}")]
    VersionNotFound(String),

    #[error("版本已被锁定（软锁）: {0}")]
    VersionLocked(String),

    #[error("版本已存在: {0}")]
    VersionAlreadyExists(String),

    #[error("资源已存在: {0}")]
    AlreadyExists(String),

    #[error("HEAD 并发冲突: {0}")]
    HeadConflict(String),

    #[error("目录名不合法（仅允许英文字母、数字、下划线与短横线，且不能为 HEAD 或 v{{N}}）: {0}")]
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

    #[error("物理文件系统 IO 错误: {0}")]
    IoError(String),

    #[error("YAML 索引解析或序列化错误: {0}")]
    YamlError(String),

    #[error("JSON 解析错误: {0}")]
    JsonError(String),

    #[error("非法操作或业务约束冲突: {0}")]
    InvalidOperation(String),

    #[error("未授权访问或 Token 无效: {0}")]
    Unauthorized(String),
}

impl VcsError {
    /// 获取业务错误标识码
    pub fn error_code(&self) -> &'static str {
        match self {
            VcsError::WorkspaceNotFound(_) => "WORKSPACE_NOT_FOUND",
            VcsError::VersionNotFound(_) => "VERSION_NOT_FOUND",
            VcsError::VersionLocked(_) => "VERSION_LOCKED",
            VcsError::VersionAlreadyExists(_) => "VERSION_ALREADY_EXISTS",
            VcsError::AlreadyExists(_) => "ALREADY_EXISTS",
            VcsError::HeadConflict(_) => "HEAD_CONFLICT",
            VcsError::InvalidVersionName(_) => "INVALID_VERSION_NAME",
            VcsError::PathTraversal(_) => "PATH_TRAVERSAL_FORBIDDEN",
            VcsError::CycleDetected(_) => "DAG_CYCLE_DETECTED",
            VcsError::BranchNotFound(_) => "BRANCH_NOT_FOUND",
            VcsError::TagNotFound(_) => "TAG_NOT_FOUND",
            VcsError::FileNotFound(_) => "FILE_NOT_FOUND",
            VcsError::TrashItemNotFound(_) => "TRASH_ITEM_NOT_FOUND",
            VcsError::IoError(_) => "IO_ERROR",
            VcsError::YamlError(_) => "YAML_PARSE_ERROR",
            VcsError::JsonError(_) => "JSON_PARSE_ERROR",
            VcsError::InvalidOperation(_) => "INVALID_OPERATION",
            VcsError::Unauthorized(_) => "UNAUTHORIZED",
        }
    }

    /// 语义化 CLI 退出码：1 通用 / 2 参数与校验 / 3 未找到 / 4 锁或并发冲突
    pub fn exit_code(&self) -> u8 {
        match self {
            VcsError::InvalidVersionName(_)
            | VcsError::PathTraversal(_)
            | VcsError::CycleDetected(_)
            | VcsError::InvalidOperation(_) => 2,
            VcsError::WorkspaceNotFound(_)
            | VcsError::VersionNotFound(_)
            | VcsError::BranchNotFound(_)
            | VcsError::TagNotFound(_)
            | VcsError::FileNotFound(_)
            | VcsError::TrashItemNotFound(_) => 3,
            VcsError::VersionLocked(_)
            | VcsError::VersionAlreadyExists(_)
            | VcsError::AlreadyExists(_)
            | VcsError::HeadConflict(_) => 4,
            VcsError::IoError(_)
            | VcsError::YamlError(_)
            | VcsError::JsonError(_)
            | VcsError::Unauthorized(_) => 1,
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

impl IntoResponse for VcsError {
    fn into_response(self) -> Response {
        let status = match &self {
            VcsError::WorkspaceNotFound(_) => StatusCode::NOT_FOUND,
            VcsError::VersionNotFound(_) => StatusCode::NOT_FOUND,
            VcsError::VersionLocked(_) => StatusCode::FORBIDDEN,
            VcsError::VersionAlreadyExists(_) => StatusCode::CONFLICT,
            VcsError::AlreadyExists(_) => StatusCode::CONFLICT,
            VcsError::HeadConflict(_) => StatusCode::CONFLICT,
            VcsError::InvalidVersionName(_) => StatusCode::BAD_REQUEST,
            VcsError::PathTraversal(_) => StatusCode::BAD_REQUEST,
            VcsError::CycleDetected(_) => StatusCode::BAD_REQUEST,
            VcsError::BranchNotFound(_) => StatusCode::NOT_FOUND,
            VcsError::TagNotFound(_) => StatusCode::NOT_FOUND,
            VcsError::FileNotFound(_) => StatusCode::NOT_FOUND,
            VcsError::TrashItemNotFound(_) => StatusCode::NOT_FOUND,
            VcsError::IoError(_) => StatusCode::INTERNAL_SERVER_ERROR,
            VcsError::YamlError(_) => StatusCode::BAD_REQUEST,
            VcsError::JsonError(_) => StatusCode::BAD_REQUEST,
            VcsError::InvalidOperation(_) => StatusCode::BAD_REQUEST,
            VcsError::Unauthorized(_) => StatusCode::UNAUTHORIZED,
        };

        let body = Json(json!({
            "error": self.to_string(),
            "code": self.error_code(),
        }));

        (status, body).into_response()
    }
}
