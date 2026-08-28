import { Node, Edge } from '@xyflow/react';
import { DagNode, DagNodeData } from '../../types';

export type LayoutMode = 'lane' | 'compact';

export interface LayoutResult {
  nodes: Node<DagNodeData>[];
  edges: Edge[];
  orderedBranches: string[];
}

export const LANE_CONFIG = {
  laneHeight: 215,
  colWidth: 360,
  nodeWidth: 240,
  nodeHeight: 140,
  startX: 0,
  startY: 0,
};

export const COMPACT_CONFIG = {
  baseHeight: 135,
  tagExtraHeight: 25,
  gapY: 35,
  colWidth: 350,
  nodeWidth: 240,
  nodeHeight: 140,
  startX: 0,
  startY: 0,
};

/**
 * 分支血统拓扑排序算法 (Topological Branch-Lane Ordering)
 * 纯图论推导：主干 (Depth 0) -> 派生分支 (Depth 1) -> 合并分支 (Depth 2...)
 * 保证零反向交叉与物理单向血统流动
 */
export function sortBranchesTopologically(nodes: DagNode[]): string[] {
  const allBranches = Array.from(
    new Set(
      nodes
        .map((n) => n.data?.version?.meta?.branch)
        .filter((b): b is string => Boolean(b))
    )
  );

  if (allBranches.length === 0) return ['main'];

  // 1. 计算每个分支的最早版本创建时间与依赖分支
  const branchEarliestTime = new Map<string, string>();
  const branchParents = new Map<string, Set<string>>();
  const nodeBranchMap = new Map<string, string>();

  nodes.forEach((n) => {
    const branch = n.data?.version?.meta?.branch || 'main';
    nodeBranchMap.set(n.id, branch);
    const createdAt = n.data?.version?.meta?.created_at || '';
    if (!branchEarliestTime.has(branch) || createdAt < branchEarliestTime.get(branch)!) {
      branchEarliestTime.set(branch, createdAt);
    }
  });

  nodes.forEach((n) => {
    const branch = n.data?.version?.meta?.branch || 'main';
    if (!branchParents.has(branch)) branchParents.set(branch, new Set());

    const parents = n.data?.version?.meta?.parents || [];
    parents.forEach((parentId) => {
      const parentBranch = nodeBranchMap.get(parentId);
      if (parentBranch && parentBranch !== branch) {
        branchParents.get(branch)!.add(parentBranch);
      }
    });
  });

  // 2. 纯图论拓扑深度计算 (DAG Depth)
  const branchDepth = new Map<string, number>();

  function getDepth(b: string, visited = new Set<string>()): number {
    if (branchDepth.has(b)) return branchDepth.get(b)!;
    if (b === 'main' || b === 'master') {
      branchDepth.set(b, 0);
      return 0;
    }
    if (visited.has(b)) return 1;
    visited.add(b);

    const parents = Array.from(branchParents.get(b) || []);
    if (parents.length === 0) {
      branchDepth.set(b, 1);
      return 1;
    }

    let maxPDepth = 0;
    for (const p of parents) {
      const d = getDepth(p, visited);
      if (d > maxPDepth) maxPDepth = d;
    }

    const depth = maxPDepth + 1;
    branchDepth.set(b, depth);
    return depth;
  }

  allBranches.forEach((b) => getDepth(b));

  // 3. 稳定排序：按拓扑深度升序，同深度按最早出现时间升序，最后按字母顺序
  return allBranches.sort((a, b) => {
    if (a === 'main' || a === 'master') return -1;
    if (b === 'main' || b === 'master') return 1;

    const depthA = branchDepth.get(a) ?? 1;
    const depthB = branchDepth.get(b) ?? 1;
    if (depthA !== depthB) return depthA - depthB;

    const timeA = branchEarliestTime.get(a) || '';
    const timeB = branchEarliestTime.get(b) || '';
    if (timeA !== timeB) return timeA.localeCompare(timeB);

    return a.localeCompare(b);
  });
}

/**
 * 拓扑深度 (Rank) 计算
 */
export function calculateTopologicalRanks(nodes: DagNode[]): Map<string, number> {
  const nodeMap = new Map<string, DagNode>();
  nodes.forEach((n) => nodeMap.set(n.id, n));

  const rankMap = new Map<string, number>();

  function computeRank(id: string, visited = new Set<string>()): number {
    if (rankMap.has(id)) return rankMap.get(id)!;
    if (visited.has(id)) return 0;
    visited.add(id);

    const node = nodeMap.get(id);
    const parents = node?.data?.version?.meta?.parents || [];
    if (!node || parents.length === 0) {
      rankMap.set(id, 0);
      return 0;
    }

    let maxParentRank = -1;
    for (const parentId of parents) {
      const pRank = computeRank(parentId, visited);
      if (pRank > maxParentRank) maxParentRank = pRank;
    }

    const rank = maxParentRank + 1;
    rankMap.set(id, rank);
    return rank;
  }

  nodes.forEach((n) => computeRank(n.id));
  return rankMap;
}

/**
 * 1. 分支泳道排版引擎 (Branch-Lane Layout Engine)
 * 每个分支占独立一行，按拓扑血统与时序单调展开，保证任意两节点零重叠与横向清晰对齐
 */
export function computeBranchLaneLayout(nodes: DagNode[], edges: Edge[]): LayoutResult {
  if (!nodes || nodes.length === 0) return { nodes: [], edges, orderedBranches: [] };

  const orderedBranches = sortBranchesTopologically(nodes);
  const branchLaneMap = new Map<string, number>();
  orderedBranches.forEach((b, idx) => branchLaneMap.set(b, idx));

  // 1. 全局 DAG 拓扑 Rank 计算
  const rankMap = calculateTopologicalRanks(nodes);

  // 2. 按全局拓扑 Rank 升序（同 Rank 按创建时间）稳定排列所有节点
  const allNodesSorted = [...nodes].sort((a, b) => {
    const rankA = rankMap.get(a.id) ?? 0;
    const rankB = rankMap.get(b.id) ?? 0;
    if (rankA !== rankB) return rankA - rankB;

    const timeA = a.data?.version?.meta?.created_at || '';
    const timeB = b.data?.version?.meta?.created_at || '';
    return timeA.localeCompare(timeB);
  });

  // 3. 计算每个节点的最终逻辑列坐标 (colIndex)
  // 约束 1：colIndex(node) 必须严格大于其所有父节点的最终 colIndex (保持拓扑箭头单向向右)
  // 约束 2：同一个分支泳道内，后一个节点的 colIndex 必须严格大于前一个节点的 colIndex (零重叠、单调时序)
  const nodeColMap = new Map<string, number>();
  const laneMaxCol = new Map<string, number>();

  allNodesSorted.forEach((node) => {
    const branch = node.data?.version?.meta?.branch || 'main';
    const minRank = rankMap.get(node.id) ?? 0;

    // 获取所有父节点的实际列坐标
    const parents = node.data?.version?.meta?.parents || [];
    let maxParentCol = -1;
    parents.forEach((pId) => {
      const pCol = nodeColMap.get(pId);
      if (pCol !== undefined && pCol > maxParentCol) {
        maxParentCol = pCol;
      }
    });

    const currentLaneMax = laneMaxCol.get(branch) ?? -1;
    // 分配列号：至少为初始 Rank，且至少比所有父节点大 1，且比当前分支前序节点大 1
    const colIndex = Math.max(minRank, maxParentCol + 1, currentLaneMax + 1);

    nodeColMap.set(node.id, colIndex);
    laneMaxCol.set(branch, colIndex);
  });

  // 4. 生成绝对物理坐标
  const layoutedNodes: Node<DagNodeData>[] = nodes.map((node) => {
    const branch = node.data?.version?.meta?.branch || 'main';
    const laneIndex = branchLaneMap.get(branch) ?? 0;
    const colIndex = nodeColMap.get(node.id) ?? (rankMap.get(node.id) ?? 0);

    const x = colIndex * LANE_CONFIG.colWidth + LANE_CONFIG.startX;
    const y = laneIndex * LANE_CONFIG.laneHeight + LANE_CONFIG.startY;

    const tags = node.data?.version?.tags;
    const hasTags = Array.isArray(tags) && tags.length > 0;
    const nodeHeight = hasTags ? 160 : 135;

    return {
      id: node.id,
      type: 'strategyNode',
      data: node.data,
      position: { x, y },
      width: LANE_CONFIG.nodeWidth,
      height: nodeHeight,
    };
  });

  return { nodes: layoutedNodes, edges, orderedBranches };
}

/**
 * 2. 紧凑拓扑分层排版引擎 (Compact Topological Graph Layout Engine)
 * 自适应纵向动态累加高度（根据 tags 动态适配），彻底避免带 tag 卡片重叠
 */
export function computeCompactLayout(nodes: DagNode[], edges: Edge[]): LayoutResult {
  if (!nodes || nodes.length === 0) return { nodes: [], edges, orderedBranches: [] };

  const orderedBranches = sortBranchesTopologically(nodes);
  const rankMap = calculateTopologicalRanks(nodes);

  // 统计每个 rank 下的节点列表
  const rankBuckets = new Map<number, DagNode[]>();
  nodes.forEach((node) => {
    const rank = rankMap.get(node.id) ?? 0;
    if (!rankBuckets.has(rank)) rankBuckets.set(rank, []);
    rankBuckets.get(rank)!.push(node);
  });

  // 对同 rank 内节点按 branch 顺序做稳定排序
  const branchPriority = new Map<string, number>();
  orderedBranches.forEach((b, idx) => branchPriority.set(b, idx));

  rankBuckets.forEach((bucket) => {
    bucket.sort((a, b) => {
      const branchA = a.data?.version?.meta?.branch || 'main';
      const branchB = b.data?.version?.meta?.branch || 'main';
      const prioA = branchPriority.get(branchA) ?? 99;
      const prioB = branchPriority.get(branchB) ?? 99;
      return prioA - prioB;
    });
  });

  const layoutedNodes: Node<DagNodeData>[] = [];

  rankBuckets.forEach((bucket, rank) => {
    let currentY = COMPACT_CONFIG.startY;

    bucket.forEach((node) => {
      const tags = node.data?.version?.tags;
      const hasTags = Array.isArray(tags) && tags.length > 0;
      const cardHeight = COMPACT_CONFIG.baseHeight + (hasTags ? COMPACT_CONFIG.tagExtraHeight : 0);

      const x = rank * COMPACT_CONFIG.colWidth + COMPACT_CONFIG.startX;
      const y = currentY;

      layoutedNodes.push({
        id: node.id,
        type: 'strategyNode',
        data: node.data,
        position: { x, y },
        width: COMPACT_CONFIG.nodeWidth,
        height: cardHeight,
      });

      currentY += cardHeight + COMPACT_CONFIG.gapY;
    });
  });

  return { nodes: layoutedNodes, edges, orderedBranches };
}

/**
 * 统一排版调度分发入口
 */
/**
 * 3. 严格对称全景居中视口计算器 (Mathematically Symmetrical Canvas Centerer)
 * 纯几何推导，根据节点精准包围盒与容器物理尺寸，计算绝对四边等距对称的视口变换参数 (x, y, zoom)
 */
export function calculateSymmetricalViewport(
  nodes: Node<DagNodeData>[],
  containerWidth: number,
  containerHeight: number,
  padding = 0.12
): { x: number; y: number; zoom: number } {
  if (!nodes || nodes.length === 0 || containerWidth <= 0 || containerHeight <= 0) {
    return { x: 0, y: 0, zoom: 1 };
  }

  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;

  for (const n of nodes) {
    const nx = n.position.x;
    const ny = n.position.y;
    const nw = (n.width as number) || 240;
    const nh = (n.height as number) || 135;

    if (nx < minX) minX = nx;
    if (ny < minY) minY = ny;
    if (nx + nw > maxX) maxX = nx + nw;
    if (ny + nh > maxY) maxY = ny + nh;
  }

  const bw = Math.max(maxX - minX, 1);
  const bh = Math.max(maxY - minY, 1);

  const availW = containerWidth * (1 - 2 * padding);
  const availH = containerHeight * (1 - 2 * padding);

  const zoom = Math.min(availW / bw, availH / bh, 1.2);
  const screenNodeW = bw * zoom;
  const screenNodeH = bh * zoom;

  const tx = (containerWidth - screenNodeW) / 2 - minX * zoom;
  const ty = (containerHeight - screenNodeH) / 2 - minY * zoom;

  return { x: tx, y: ty, zoom };
}

export function computeLayout(
  mode: LayoutMode,
  nodes: DagNode[],
  edges: Edge[]
): LayoutResult {
  if (mode === 'compact') {
    return computeCompactLayout(nodes, edges);
  }
  return computeBranchLaneLayout(nodes, edges);
}
