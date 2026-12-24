use serde::{Deserialize, Serialize};

/// 全局持久化状态（~/.carrotquant/vcs/config.yaml，仅保留最近打开工作区列表）
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct GlobalConfig {
    #[serde(default)]
    pub recent_workspaces: Vec<String>,
}
