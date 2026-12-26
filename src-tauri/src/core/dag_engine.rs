use std::collections::{HashMap, VecDeque};
use std::path::Path;

use crate::errors::VcsError;
use crate::models::{
    DagEdge, DagGraph, DagNode, DagNodeData, VersionMeta, WorkspaceIndex,
};
use super::index_manager::IndexManager;

/// 演进拓扑 DAG 分析与排版计算引擎
pub struct DagEngine;

impl DagEngine {
    /// 环路依赖检测 (Cycle Detection)
    /// 采用 DFS 染色法（White/Gray/Black），若遍历中再次遇到 Gray 节点则判定为存在环路
    pub fn detect_cycle(versions: &HashMap<String, VersionMeta>) -> Result<(), VcsError> {
        let mut visited: HashMap<&str, u8> = HashMap::new(); // 0 = 未访问, 1 = 访问中, 2 = 访问完成

        fn dfs<'a>(
            node: &'a str,
            versions: &'a HashMap<String, VersionMeta>,
            visited: &mut HashMap<&'a str, u8>,
            path: &mut Vec<&'a str>,
        ) -> Result<(), VcsError> {
            visited.insert(node, 1);
            path.push(node);

            if let Some(meta) = versions.get(node) {
                for parent in &meta.parents {
                    if let Some(&state) = visited.get(parent.as_str()) {
                        if state == 1 {
                            // 发现环路
                            path.push(parent.as_str());
                            let cycle_str = path.join(" -> ");
                            return Err(VcsError::CycleDetected(format!(
                                "策略演进树存在环路依赖: {}",
                                cycle_str
                            )));
                        }
                    } else if versions.contains_key(parent) {
                        dfs(parent.as_str(), versions, visited, path)?;
                    }
                }
            }

            path.pop();
            visited.insert(node, 2);
            Ok(())
        }

        let mut path = Vec::new();
        for node in versions.keys() {
            if visited.get(node.as_str()).copied().unwrap_or(0) == 0 {
                dfs(node.as_str(), versions, &mut visited, &mut path)?;
            }
        }

        Ok(())
    }

    /// 统一删除与祖父节点桥接继承 (Parent Adoption & Lineage Bridging)
    /// 从 index 中剥离目标节点，下游子版本自动继承被删除节点的 parents，保持演进血统不中断
    pub fn prune_version(index: &mut WorkspaceIndex, deleted_version: &str) {
        // 1. 获取被删除节点的父节点列表（祖父节点）与所属分支
        let (grandparent_parents, deleted_branch) = index
            .versions
            .get(deleted_version)
            .map(|m| (m.parents.clone(), m.branch.clone()))
            .unwrap_or_default();

        // 2. 移除被删除节点本身
        index.versions.remove(deleted_version);

        // 3. 遍历其余所有版本，若其 parent 包含 deleted_version，则剔除并继承其祖父节点（去重且避免自引用）
        for (ver_id, meta) in index.versions.iter_mut() {
            if meta.parents.iter().any(|p| p == deleted_version) {
                // 移除被删除的节点
                meta.parents.retain(|p| p != deleted_version);

                // 继承被删除节点的 parents（桥接连接到上上级）
                for gp in &grandparent_parents {
                    if gp != ver_id && !meta.parents.contains(gp) {
                        meta.parents.push(gp.clone());
                    }
                }
            }
        }

        // 4. 检查分支指针，若某分支正指向被删除节点：
        //    - 优先回拨至属于该分支的最新剩余版本；
        //    - 若该分支只是借用其他分支版本作为起点（无自有提交），则回退至被删节点仍存在的父节点，避免静默删分支；
        //    - 若为被删节点自有分支且已无任何剩余版本，则安全移除分支。
        let mut branches_to_update = Vec::new();
        for (branch_name, target_ver) in &index.branches {
            if target_ver.as_deref() == Some(deleted_version) {
                branches_to_update.push(branch_name.clone());
            }
        }
        for branch_name in branches_to_update {
            let latest_for_branch = index
                .versions
                .iter()
                .filter(|(_, meta)| meta.branch == branch_name)
                .max_by_key(|(id, _)| IndexManager::extract_version_number(id).unwrap_or(0))
                .map(|(id, _)| id.clone())
                .or_else(|| {
                    if branch_name != deleted_branch {
                        grandparent_parents
                            .iter()
                            .find(|gp| index.versions.contains_key(gp.as_str()))
                            .cloned()
                    } else {
                        None
                    }
                });

            if let Some(fallback_ver) = latest_for_branch {
                index.branches.insert(branch_name, Some(fallback_ver));
            } else {
                index.branches.shift_remove(&branch_name);
            }
        }

        // 5. 清洗标签
        index.tags.retain(|_, ver| ver != deleted_version);

        // 6. 若当前激活版本被删除，优先回拨至当前 active_branch 分支头，避免跨分支失配卡死提交
        if index.active_version.as_deref() == Some(deleted_version) {
            let branch_head = index
                .branches
                .get(&index.active_branch)
                .and_then(|v| v.as_ref())
                .filter(|v| index.versions.contains_key(v.as_str()))
                .cloned();
            index.active_version = branch_head.or_else(|| {
                index
                    .versions
                    .keys()
                    .max_by_key(|id| IndexManager::extract_version_number(id).unwrap_or(0))
                    .cloned()
            });
            // 若回落到其他分支版本，同步对齐 active_branch
            Self::align_active_branch(index);
        }

        // 7. 保证分支状态机自洽：全库清空时重置为 main -> null，避免悬空 active_branch
        if index.branches.is_empty() {
            index.branches.insert("main".to_string(), None);
            index.active_branch = "main".to_string();
        } else if !index.branches.contains_key(&index.active_branch) {
            Self::align_active_branch(index);
            if !index.branches.contains_key(&index.active_branch) {
                if let Some((first_branch, _)) = index.branches.first() {
                    index.active_branch = first_branch.clone();
                }
            }
        }
    }

    /// 按当前 active_version 所属分支对齐 active_branch（仅当目标分支仍存在时切换）
    fn align_active_branch(index: &mut WorkspaceIndex) {
        if let Some(act_ver) = &index.active_version {
            if let Some(meta) = index.versions.get(act_ver) {
                if index.branches.contains_key(&meta.branch) {
                    index.active_branch = meta.branch.clone();
                }
            }
        }
    }

    /// 构建供 ReactFlow 画布使用的 DAG 图谱结构（包含富节点与正向演进连线）
    pub fn build_dag_graph(
        workspace_root: &Path,
        index_mgr: &IndexManager,
        index: &WorkspaceIndex,
    ) -> Result<DagGraph, VcsError> {
        // 先进行环路检测
        Self::detect_cycle(&index.versions)?;

        let mut nodes = Vec::new();
        let mut edges = Vec::new();

        // 拓扑分层计算（用于初始默认坐标，前端 Dagre 会做更精细的弹性排版）
        let ranks = Self::calculate_topological_ranks(index);

        for (ver_id, meta) in &index.versions {
            let detail = index_mgr.get_version_detail(workspace_root, index, ver_id)?;
            let rank = ranks.get(ver_id).copied().unwrap_or(0);

            // 构造纯拓扑节点（不包含前端画布坐标与渲染类型）
            nodes.push(DagNode {
                id: ver_id.clone(),
                rank,
                data: DagNodeData {
                    id: ver_id.clone(),
                    version: detail,
                },
            });

            // 构造连线：由 父版本 -> 当前子版本 (正向演进)
            for parent_id in &meta.parents {
                if index.versions.contains_key(parent_id) {
                    edges.push(DagEdge {
                        id: format!("edge_{}_to_{}", parent_id, ver_id),
                        source: parent_id.clone(),
                        target: ver_id.clone(),
                    });
                }
            }
        }

        Ok(DagGraph { nodes, edges })
    }

    /// 计算每个节点在 DAG 中的拓扑层级 (Rank / Depth)
    fn calculate_topological_ranks(index: &WorkspaceIndex) -> HashMap<String, usize> {
        let mut ranks: HashMap<String, usize> = HashMap::new();
        let mut in_degree: HashMap<String, usize> = HashMap::new();
        let mut adj: HashMap<String, Vec<String>> = HashMap::new();

        for ver_id in index.versions.keys() {
            in_degree.insert(ver_id.clone(), 0);
            adj.insert(ver_id.clone(), Vec::new());
        }

        for (child_id, meta) in &index.versions {
            for parent_id in &meta.parents {
                if index.versions.contains_key(parent_id) {
                    adj.entry(parent_id.clone()).or_default().push(child_id.clone());
                    *in_degree.entry(child_id.clone()).or_default() += 1;
                }
            }
        }

        let mut queue: VecDeque<String> = VecDeque::new();
        for (node, &deg) in &in_degree {
            if deg == 0 {
                queue.push_back(node.clone());
                ranks.insert(node.clone(), 0);
            }
        }

        while let Some(u) = queue.pop_front() {
            let current_rank = ranks.get(&u).copied().unwrap_or(0);
            if let Some(children) = adj.get(&u) {
                for v in children {
                    let next_rank = current_rank + 1;
                    let r = ranks.entry(v.clone()).or_insert(0);
                    if next_rank > *r {
                        *r = next_rank;
                    }
                    if let Some(deg) = in_degree.get_mut(v) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            queue.push_back(v.clone());
                        }
                    }
                }
            }
        }

        ranks
    }
}
