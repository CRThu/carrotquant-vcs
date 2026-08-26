use serde::{Deserialize, Serialize};
use super::version::VersionDetail;

/// ReactFlow 画布节点位置
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NodePosition {
    pub x: f64,
    pub y: f64,
}

/// ReactFlow 画布节点数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DagNodeData {
    pub id: String,
    pub version: VersionDetail,
}

/// ReactFlow DAG 拓扑节点
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DagNode {
    pub id: String,
    #[serde(rename = "type")]
    pub node_type: String, // e.g. "strategyNode"
    pub position: NodePosition,
    pub data: DagNodeData,
}

/// ReactFlow DAG 连线
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DagEdge {
    pub id: String,
    pub source: String,
    pub target: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub animated: bool,
}

/// 演进拓扑图响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DagGraph {
    pub nodes: Vec<DagNode>,
    pub edges: Vec<DagEdge>,
}
