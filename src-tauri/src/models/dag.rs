use serde::{Deserialize, Serialize};
use super::version::VersionDetail;

/// DAG 拓扑节点数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DagNodeData {
    pub id: String,
    pub version: VersionDetail,
}

/// 纯拓扑 DAG 节点（不含 ReactFlow 等视图层坐标与节点类型）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DagNode {
    pub id: String,
    pub rank: usize,
    pub data: DagNodeData,
}

/// DAG 拓扑有向边
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DagEdge {
    pub id: String,
    pub source: String,
    pub target: String,
}

/// 演进拓扑图响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DagGraph {
    pub nodes: Vec<DagNode>,
    pub edges: Vec<DagEdge>,
}
