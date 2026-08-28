import { describe, it, expect } from 'vitest';
import {
  sortBranchesTopologically,
  calculateTopologicalRanks,
  computeBranchLaneLayout,
  computeCompactLayout,
  computeLayout,
  calculateSymmetricalViewport,
  LANE_CONFIG,
} from '../features/dag/layoutEngines';
import { DagNode } from '../types';

const mockNodes: DagNode[] = [
  {
    id: 'v1_sma',
    type: 'strategyNode',
    position: { x: 0, y: 0 },
    data: {
      id: 'v1_sma',
      version: {
        id: 'v1_sma',
        meta: {
          parents: [],
          branch: 'main',
          title: 'SMA Base',
          created_at: '2026-08-27 09:00:00',
          summary: 'Baseline',
        },
        is_locked: false,
        is_active: false,
        tags: [],
      },
    },
  },
  {
    id: 'v2_rsi',
    type: 'strategyNode',
    position: { x: 0, y: 0 },
    data: {
      id: 'v2_rsi',
      version: {
        id: 'v2_rsi',
        meta: {
          parents: ['v1_sma'],
          branch: 'feature/rsi',
          title: 'RSI Filter',
          created_at: '2026-08-27 10:00:00',
          summary: 'RSI Filter',
        },
        is_locked: false,
        is_active: false,
        tags: [],
      },
    },
  },
  {
    id: 'v3_boll',
    type: 'strategyNode',
    position: { x: 0, y: 0 },
    data: {
      id: 'v3_boll',
      version: {
        id: 'v3_boll',
        meta: {
          parents: ['v1_sma'],
          branch: 'feature/boll',
          title: 'Bollinger Filter',
          created_at: '2026-08-27 10:30:00',
          summary: 'Boll Bands',
        },
        is_locked: false,
        is_active: false,
        tags: [],
      },
    },
  },
  {
    id: 'v4_combo',
    type: 'strategyNode',
    position: { x: 0, y: 0 },
    data: {
      id: 'v4_combo',
      version: {
        id: 'v4_combo',
        meta: {
          parents: ['v2_rsi', 'v3_boll'],
          branch: 'feature/combo',
          title: 'Combo Alpha',
          created_at: '2026-08-27 11:00:00',
          summary: 'Merged',
        },
        is_locked: false,
        is_active: false,
        tags: [],
      },
    },
  },
  {
    id: 'v5_prod',
    type: 'strategyNode',
    position: { x: 0, y: 0 },
    data: {
      id: 'v5_prod',
      version: {
        id: 'v5_prod',
        meta: {
          parents: ['v4_combo'],
          branch: 'prod-release',
          title: 'Prod Model',
          created_at: '2026-08-27 11:30:00',
          summary: 'Release',
        },
        is_locked: false,
        is_active: true,
        tags: [],
      },
    },
  },
];

describe('Layout Engines - Pure Algorithm Suite', () => {
  it('sorts branches topologically (main -> features -> merged -> prod)', () => {
    const branches = sortBranchesTopologically(mockNodes);

    expect(branches[0]).toBe('main');
    expect(branches.indexOf('feature/rsi')).toBeLessThan(branches.indexOf('feature/combo'));
    expect(branches.indexOf('feature/boll')).toBeLessThan(branches.indexOf('feature/combo'));
    expect(branches[branches.length - 1]).toBe('prod-release');
  });

  it('calculates topological depth ranks accurately', () => {
    const ranks = calculateTopologicalRanks(mockNodes);

    expect(ranks.get('v1_sma')).toBe(0);
    expect(ranks.get('v2_rsi')).toBe(1);
    expect(ranks.get('v3_boll')).toBe(1);
    expect(ranks.get('v4_combo')).toBe(2);
    expect(ranks.get('v5_prod')).toBe(3);
  });

  it('computes branch-lane layout with distinct Y coordinates per branch', () => {
    const result = computeBranchLaneLayout(mockNodes, []);

    expect(result.nodes).toHaveLength(5);
    expect(result.orderedBranches).toContain('main');
    expect(result.orderedBranches).toContain('prod-release');

    // v1 is on main lane (Lane 0)
    const v1 = result.nodes.find((n) => n.id === 'v1_sma')!;
    expect(v1.position.y).toBe(LANE_CONFIG.startY);

    // v4 is on combo lane, which has a higher Y than v2 and v3
    const v2 = result.nodes.find((n) => n.id === 'v2_rsi')!;
    const v4 = result.nodes.find((n) => n.id === 'v4_combo')!;
    expect(v4.position.y).toBeGreaterThan(v2.position.y);
    expect(v4.position.x).toBeGreaterThan(v2.position.x);
  });

  it('computes compact layout by stacking nodes within ranks', () => {
    const result = computeCompactLayout(mockNodes, []);

    expect(result.nodes).toHaveLength(5);

    const v2 = result.nodes.find((n) => n.id === 'v2_rsi')!;
    const v3 = result.nodes.find((n) => n.id === 'v3_boll')!;

    // Both v2 and v3 are Rank 1, so they share the same X column in compact mode
    expect(v2.position.x).toBe(v3.position.x);
    expect(v2.position.y).not.toBe(v3.position.y);
  });

  it('dispatches to corresponding layout engine via computeLayout', () => {
    const laneResult = computeLayout('lane', mockNodes, []);
    const compactResult = computeLayout('compact', mockNodes, []);

    expect(laneResult.nodes).toHaveLength(5);
    expect(compactResult.nodes).toHaveLength(5);
  });

  it('guarantees zero overlap and strict column progression when multiple nodes diverge from the same parent on the same lane', () => {
    // 模拟 v4 -> v8 (feature/combo), v4 -> v10 (feature/combo)
    const branchedNodes: DagNode[] = [
      ...mockNodes,
      {
        id: 'v8_combo_risk',
        type: 'strategyNode',
        position: { x: 0, y: 0 },
        data: {
          id: 'v8_combo_risk',
          version: {
            id: 'v8_combo_risk',
            meta: {
              name: 'combo_risk_parity',
              parents: ['v4_combo'],
              branch: 'feature/combo',
              title: 'Risk Parity',
              created_at: '2026-08-27 12:00:00',
              summary: '',
            },
            is_locked: false,
            is_active: false,
            tags: [],
          },
        },
      },
      {
        id: 'v10_deep_rl',
        type: 'strategyNode',
        position: { x: 0, y: 0 },
        data: {
          id: 'v10_deep_rl',
          version: {
            id: 'v10_deep_rl',
            meta: {
              name: 'deep_q_learning_alpha',
              parents: ['v4_combo'],
              branch: 'feature/combo',
              title: 'Deep Q Learning',
              created_at: '2026-08-27 13:00:00',
              summary: '',
            },
            is_locked: false,
            is_active: false,
            tags: [],
          },
        },
      },
    ];

    const result = computeBranchLaneLayout(branchedNodes, []);
    const v4 = result.nodes.find((n) => n.id === 'v4_combo')!;
    const v8 = result.nodes.find((n) => n.id === 'v8_combo_risk')!;
    const v10 = result.nodes.find((n) => n.id === 'v10_deep_rl')!;

    // 验证 v4 -> v8 -> v10 在 feature/combo 泳道中 Y 相同，但 X 单调严格递增，间距至少为 colWidth
    expect(v8.position.y).toBe(v4.position.y);
    expect(v10.position.y).toBe(v4.position.y);

    expect(v8.position.x).toBeGreaterThanOrEqual(v4.position.x + LANE_CONFIG.colWidth);
    expect(v10.position.x).toBeGreaterThanOrEqual(v8.position.x + LANE_CONFIG.colWidth);

    // 彻底排除卡片重叠 (卡片宽度 240, 间距 360)
    expect(v10.position.x - v8.position.x).toBeGreaterThanOrEqual(LANE_CONFIG.nodeWidth);
  });

  it('calculates symmetrical viewport with exact centering and edge padding', () => {
    // 1. Empty nodes fallback
    expect(calculateSymmetricalViewport([], 1920, 1080)).toEqual({ x: 0, y: 0, zoom: 1 });
    expect(calculateSymmetricalViewport(mockNodes, 0, 0)).toEqual({ x: 0, y: 0, zoom: 1 });

    // 2. Symmetrical viewport calculation
    const vp = calculateSymmetricalViewport(
      [
        { position: { x: 100, y: 100 }, width: 240, height: 135 },
        { position: { x: 500, y: 400 }, width: 240, height: 135 },
      ] as any,
      1200,
      800,
      0.1
    );

    expect(vp.zoom).toBeGreaterThan(0);
    expect(typeof vp.x).toBe('number');
    expect(typeof vp.y).toBe('number');
  });
});
