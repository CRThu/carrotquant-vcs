use serde::{Deserialize, Serialize};

/// 全局软件偏好配置（持久化于 ~/.carrotquant/vcs/config.yaml）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GlobalConfig {
    #[serde(default)]
    pub recent_workspaces: Vec<String>,
    #[serde(default)]
    pub default_workspace: Option<String>,
    #[serde(default = "default_editor_command")]
    pub editor_command: String, // e.g. "code", "pycharm64.exe"
    #[serde(default = "default_server_port")]
    pub server_port: u16,
    #[serde(default = "default_theme")]
    pub theme: String,
}

fn default_editor_command() -> String {
    "code".to_string()
}

fn default_server_port() -> u16 {
    28888
}

fn default_theme() -> String {
    "dark".to_string()
}

impl Default for GlobalConfig {
    fn default() -> Self {
        Self {
            recent_workspaces: Vec::new(),
            default_workspace: None,
            editor_command: default_editor_command(),
            server_port: default_server_port(),
            theme: default_theme(),
        }
    }
}

/// 全局配置更新请求 (PUT /api/v1/config)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateGlobalConfigRequest {
    pub editor_command: Option<String>,
    pub server_port: Option<u16>,
    pub theme: Option<String>,
    pub default_workspace: Option<String>,
}

/// 唤起外部工具请求 (POST /api/v1/system/open)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenSystemTargetRequest {
    pub target: String, // "ide" 或 "explorer"
    pub version_id: Option<String>,
}
