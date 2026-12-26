use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};
use std::path::Path;

use crate::errors::VcsError;
use crate::models::{
    version_sort_key, DagEdge, DagGraph, DagNode, DagNodeData, VersionMeta, WorkspaceIndex,
};
use super::index_manager::IndexManager;

/// 演进拓扑 DAG 分析与排版计算引擎
pub struct DagEngine;

impl DagEngine {
    /// 判断 target 是否等于或为任一 start 节点的 DAG 祖先（防御环路无限循环）
    pub fn is_ancestor_or_self(
        versions: &HashMap<String, VersionMeta>,
        target: &str,
        starts: &[String],
    ) -> bool {
        let mut stack: Vec<&str> = starts.iter().map(String::as_str).collect();
        let mut visited: HashSet<&str> = HashSet::new();
        while let Some(curr) = stack.pop() {
            if curr == target {
                return true;
            }
            if !visited.insert(curr) {
                continue;
            }
            if let Some(meta) = versions.get(curr) {
                for p in &meta.parents {
                    stack.push(p.as_str());
                }
            }
        }
        false
    }

    /// 返回指定分支内没有同分支子节点的叶节点列表（按 version_sort_key 降序确定性排列）
    pub fn branch_leaves(versions: &HashMap<String, VersionMeta>, branch: &str) -> Vec<String> {
        let mut has_same_branch_child: HashSet<&str> = HashSet::new();
        for meta in versions.values() {
            if meta.branch != branch {
                continue;
            }
            for p in &meta.parents {
                if versions.get(p).is_some_and(|pm| pm.branch == branch) {
                    has_same_branch_child.insert(p.as_str());
                }
            }
        }
        let mut leaves: Vec<String> = versions
            .iter()
            .filter(|(id, meta)| meta.branch == branch && !has_same_branch_child.contains(id.as_str()))
            .map(|(id, _)| id.clone())
            .collect();
        leaves.sort_by(|a, b| version_sort_key(b).cmp(&version_sort_key(a)));
        leaves
    }

    /// 拓扑逆序排列全部版本 ID（子/叶节点严格在父节点之前；并行无依赖节点统一按 version_sort_key 降序决胜）
    pub fn topo_order_ids_desc(versions: &HashMap<String, VersionMeta>) -> Vec<String> {
        let mut child_count: HashMap<&str, usize> = HashMap::new();
        let mut parents_adj: HashMap<&str, Vec<&str>> = HashMap::new();

        for id in versions.keys() {
            child_count.insert(id.as_str(), 0);
            parents_adj.insert(id.as_str(), Vec::new());
        }
        for (child_id, meta) in versions {
            let mut seen_parents: HashSet<&str> = HashSet::new();
            for p in &meta.parents {
                if p != child_id && versions.contains_key(p) && seen_parents.insert(p.as_str()) {
                    parents_adj.entry(child_id.as_str()).or_default().push(p.as_str());
                    *child_count.entry(p.as_str()).or_default() += 1;
                }
            }
        }

        // 与 branch_leaves / 环路补齐共享 version_sort_key 降序口径，避免非 v{N} 与 v0 撞键或正反冲突
        let mut heap: BinaryHeap<(u64, String)> = BinaryHeap::new();
        for (&id, &deg) in &child_count {
            if deg == 0 {
                let (num, _) = version_sort_key(id);
                heap.push((num, id.to_string()));
            }
        }

        let mut ordered = Vec::with_capacity(versions.len());
        let mut emitted: HashSet<String> = HashSet::new();
        while let Some((_, curr)) = heap.pop() {
            if !emitted.insert(curr.clone()) {
                continue;
            }
            ordered.push(curr.clone());
            if let Some(ps) = parents_adj.get(curr.as_str()) {
                for &p in ps {
                    if let Some(deg) = child_count.get_mut(p) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            let (num, _) = version_sort_key(p);
                            heap.push((num, p.to_string()));
                        }
                    }
                }
            }
        }

        // 若索引存在异常环路，按 version_sort_key 降序补齐剩余节点，保证不丢节点且不死循环
        if ordered.len() < versions.len() {
            let mut rest: Vec<String> = versions
                .keys()
                .filter(|id| !emitted.contains(*id))
                .cloned()
                .collect();
            rest.sort_by(|a, b| version_sort_key(b).cmp(&version_sort_key(a)));
            ordered.extend(rest);
        }

        ordered
    }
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

    /// 统一删除与祖父节点桥接继承（严格校验版：多并行叶节点时拒绝静默猜测，须传 explicit_head）
    pub fn prune_version_with_head(
        index: &mut WorkspaceIndex,
        deleted_version: &str,
        explicit_head: Option<&str>,
    ) -> Result<(), VcsError> {
        Self::prune_version_inner(index, deleted_version, explicit_head, false)
    }

    /// 统一删除与祖父节点桥接继承（自愈模式，供 reindex 清洗失效物理目录等无交互场景使用）
    pub fn prune_version(index: &mut WorkspaceIndex, deleted_version: &str) {
        let _ = Self::prune_version_inner(index, deleted_version, None, true);
    }

    fn prune_version_inner(
        index: &mut WorkspaceIndex,
        deleted_version: &str,
        explicit_head: Option<&str>,
        allow_tiebreak_fallback: bool,
    ) -> Result<(), VcsError> {
        if let Some(head_id) = explicit_head {
            if head_id == deleted_version {
                return Err(VcsError::InvalidOperation(
                    "指定的 --head 不能是被删除的版本本身".to_string(),
                ));
            }
            if !index.versions.contains_key(head_id) {
                return Err(VcsError::VersionNotFound(head_id.to_string()));
            }
        }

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
                meta.parents.retain(|p| p != deleted_version);
                for gp in &grandparent_parents {
                    if gp != ver_id && !meta.parents.contains(gp) {
                        meta.parents.push(gp.clone());
                    }
                }
            }
        }

        // 4. 检查分支指针，按拓扑叶节点回拨；出现多并行叶节点时非自愈模式显式报错要求 --head
        let mut branches_to_update = Vec::new();
        for (branch_name, target_ver) in &index.branches {
            if target_ver.as_deref() == Some(deleted_version) {
                branches_to_update.push(branch_name.clone());
            }
        }
        if branches_to_update.is_empty() {
            if let Some(h) = explicit_head {
                return Err(VcsError::InvalidOperation(format!(
                    "版本 '{}' 不是任何分支的头指针，无需指定 --head '{}'",
                    deleted_version, h
                )));
            }
        }
        let mut ambiguous_matched = false;
        let mut unique_targets: HashSet<String> = HashSet::new();
        let branches_len = branches_to_update.len();
        for branch_name in branches_to_update {
            let leaves = Self::branch_leaves(&index.versions, &branch_name);
            let mut seen_gp: HashSet<&str> = HashSet::new();
            let unique_gp: Vec<&String> = grandparent_parents
                .iter()
                .filter(|gp| seen_gp.insert(gp.as_str()))
                .collect();
            let fallback_ver = if leaves.len() == 1 {
                unique_targets.insert(leaves[0].clone());
                Some(leaves[0].clone())
            } else if leaves.len() > 1 {
                if let Some(h) = explicit_head {
                    if leaves.iter().any(|l| l == h) {
                        ambiguous_matched = true;
                        Some(h.to_string())
                    } else {
                        return Err(VcsError::InvalidOperation(format!(
                            "指定的 --head '{}' 不属于分支 '{}' 的剩余叶节点 {:?}",
                            h, branch_name, leaves
                        )));
                    }
                } else {
                    let parent_leaves: Vec<&String> = unique_gp
                        .iter()
                        .copied()
                        .filter(|gp| leaves.contains(*gp))
                        .collect();
                    if parent_leaves.len() == 1 {
                        Some(parent_leaves[0].clone())
                    } else if allow_tiebreak_fallback {
                        Some(leaves[0].clone())
                    } else {
                        return Err(VcsError::InvalidOperation(format!(
                            "分支 '{}' 删除 '{}' 后存在多个并行叶节点 {:?}，请使用 --head <REF> 指定新的分支头指针",
                            branch_name, deleted_version, leaves
                        )));
                    }
                }
            } else if index.versions.values().any(|m| m.branch == branch_name) {
                // 分支仍含版本但无叶节点说明该分支存在异常环路；严禁误删非空分支制造悬空 meta.branch
                if !allow_tiebreak_fallback {
                    return Err(VcsError::CycleDetected(format!(
                        "分支 '{}' 存在环路依赖，无法安全回拨分支头指针",
                        branch_name
                    )));
                }
                let mut cyc_ids: Vec<String> = index
                    .versions
                    .iter()
                    .filter(|(_, m)| m.branch == branch_name)
                    .map(|(id, _)| id.clone())
                    .collect();
                cyc_ids.sort_by(|a, b| version_sort_key(b).cmp(&version_sort_key(a)));
                cyc_ids.into_iter().next()
            } else if branch_name != deleted_branch {
                let raw_surviving: Vec<String> = unique_gp
                    .iter()
                    .copied()
                    .filter(|gp| index.versions.contains_key(gp.as_str()))
                    .cloned()
                    .collect();
                // 过滤已被其他存活父节点覆盖的祖先，避免把旧祖先留在候选池导致误回拨
                let frontier: Vec<String> = raw_surviving
                    .iter()
                    .filter(|cand| {
                        !raw_surviving.iter().any(|other| {
                            other != *cand
                                && Self::is_ancestor_or_self(
                                    &index.versions,
                                    cand.as_str(),
                                    std::slice::from_ref(other),
                                )
                        })
                    })
                    .cloned()
                    .collect();
                let surviving_parents = if frontier.is_empty() {
                    raw_surviving
                } else {
                    frontier
                };
                if surviving_parents.len() == 1 {
                    unique_targets.insert(surviving_parents[0].clone());
                    Some(surviving_parents[0].clone())
                } else if surviving_parents.len() > 1 {
                    if let Some(h) = explicit_head {
                        if surviving_parents.iter().any(|p| p == h) {
                            ambiguous_matched = true;
                            Some(h.to_string())
                        } else {
                            return Err(VcsError::InvalidOperation(format!(
                                "指定的 --head '{}' 不属于分支 '{}' 删除借用节点 '{}' 后的候选父节点 {:?}",
                                h, branch_name, deleted_version, surviving_parents
                            )));
                        }
                    } else if allow_tiebreak_fallback {
                        Some(surviving_parents[0].clone())
                    } else {
                        return Err(VcsError::InvalidOperation(format!(
                            "分支 '{}' 删除借用节点 '{}' 后存在多个父候选 {:?}，请使用 --head <REF> 指定新的分支头指针",
                            branch_name, deleted_version, surviving_parents
                        )));
                    }
                } else {
                    None
                }
            } else {
                None
            };

            if let Some(ver) = fallback_ver {
                index.branches.insert(branch_name, Some(ver));
            } else {
                index.branches.shift_remove(&branch_name);
            }
        }
        if let Some(h) = explicit_head {
            let unique_matches = !ambiguous_matched && unique_targets.len() == 1 && unique_targets.contains(h);
            let ok_for_branches = ambiguous_matched || (branches_len >= 1 && unique_matches);
            if !ok_for_branches {
                return Err(VcsError::InvalidOperation(format!(
                    "指定的 --head '{}' 与删除 '{}' 后的新分支头候选不一致",
                    h, deleted_version
                )));
            }
        }

        // 5. 清洗标签
        index.tags.retain(|_, ver| ver != deleted_version);

        // 6. 若当前激活版本被删除，优先回拨至 active_branch 分支头（保持借用分支不漂移），其次存活直接父节点，最后取拓扑逆序首位
        if index.active_version.as_deref() == Some(deleted_version) {
            let branch_head = index
                .branches
                .get(&index.active_branch)
                .and_then(|v| v.as_ref())
                .filter(|v| index.versions.contains_key(v.as_str()))
                .cloned();
            if let Some(bh) = branch_head {
                index.active_version = Some(bh);
            } else {
                let topo_desc = Self::topo_order_ids_desc(&index.versions);
                let parent_fallback = grandparent_parents
                    .iter()
                    .filter(|gp| index.versions.contains_key(gp.as_str()))
                    .min_by_key(|gp| {
                        topo_desc
                            .iter()
                            .position(|id| id == *gp)
                            .unwrap_or(usize::MAX)
                    })
                    .cloned();
                index.active_version = parent_fallback.or_else(|| topo_desc.into_iter().next());
                Self::align_active_branch(index);
            }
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
        Ok(())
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

        let ordered_ids = Self::topo_order_ids_desc(&index.versions);
        for ver_id in ordered_ids {
            let Some(meta) = index.versions.get(&ver_id) else {
                continue;
            };
            let detail = index_mgr.get_version_detail(workspace_root, index, &ver_id)?;
            let rank = ranks.get(&ver_id).copied().unwrap_or(0);

            // 构造纯拓扑节点（不包含前端画布坐标与渲染类型）
            nodes.push(DagNode {
                id: ver_id.clone(),
                rank,
                data: DagNodeData {
                    id: ver_id.clone(),
                    version: detail,
                },
            });

            // 构造连线：由 父版本 -> 当前子版本 (正向演进；排序并去重防重复 Edge ID)
            let mut sorted_parents = meta.parents.clone();
            sorted_parents.sort_by(|a, b| version_sort_key(a).cmp(&version_sort_key(b)));
            sorted_parents.dedup();
            for parent_id in sorted_parents {
                if index.versions.contains_key(&parent_id) {
                    edges.push(DagEdge {
                        id: format!("edge_{}_to_{}", parent_id, ver_id),
                        source: parent_id,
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
