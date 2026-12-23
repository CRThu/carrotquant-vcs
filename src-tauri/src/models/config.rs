use serde::{Deserialize, Serialize};

/// 全局软件偏好配置（持久化于 ~/.carrotquant/vcs/config.yaml）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GlobalConfig {
    #[serde(default)]
    pub recent_workspaces: Vec<String>,
    #[serde(default = "default_server_port")]
    pub server_port: u16,
}

fn default_server_port() -> u16 {
    28888
}

impl Default for GlobalConfig {
    fn default() -> Self {
        Self {
            recent_workspaces: Vec::new(),
            server_port: default_server_port(),
        }
    }
}

/// 全局配置更新请求 (PUT /api/v1/config)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateGlobalConfigRequest {
    pub server_port: Option<u16>,
}
