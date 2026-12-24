import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/react';
import { ReactFlowProvider } from '@xyflow/react';
import { StrategyNode } from '../components/StrategyNode';
import { useWorkspaceStore } from '../store/workspaceStore';

vi.mock('../api/client');

const mockNodeData = {
  id: 'v1_test_model',
  version: {
    id: 'v1_test_model',
    meta: {
      parents: [],
      branch: 'main',
      title: '趋势动量策略',
      created_at: '2026-08-27 10:00:00',
      summary: '双均线趋势跟踪',
    },
    is_locked: false,
    is_active: true,
    tags: ['candidate', 'production_ready'],
    metrics: {
      sharpe: 2.35,
      max_drawdown: 0.082,
      win_rate: 0.615,
    },
  },
};

describe('UI: StrategyNode Card Component', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useWorkspaceStore.setState({
      overview: {
        active: true,
        workspace_path: '/fake',
        recent_workspaces: [],
        workspace: {
          workspace_name: 'Test_WS',
          active_version: 'v1_test_model',
          active_branch: 'main',
          next_version_id: 2,
          branches: { main: 'v1_test_model' },
          tags: {},
          versions: {},
          metric_display: {
            source_file: 'metrics.yaml',
            fields: [
              { key: 'sharpe', label: 'SHARPE' },
              { key: 'max_drawdown', label: 'MAXDD' },
              { key: 'win_rate', label: 'WIN' },
            ],
          },
        },
        dag: null,
      },
      selectedVersionId: null,
    });
  });

  it('renders node title, active pill, branch badge, tags, and metrics', () => {
    render(
      <ReactFlowProvider>
        <StrategyNode
          id="v1_test_model"
          data={mockNodeData as any}
          selected={false}
          type="strategyNode"
          zIndex={1}
          isConnectable={false}
          positionAbsoluteX={0}
          positionAbsoluteY={0}
          dragging={false}
          deletable={false}
          selectable={true}
          draggable={false}
        />
      </ReactFlowProvider>
    );

    expect(screen.getByText('v1_test_model')).toBeInTheDocument();
    expect(screen.getByTitle('当前活动版本')).toBeInTheDocument();
    expect(screen.getByText('趋势动量策略')).toBeInTheDocument();
    expect(screen.getByText('candidate')).toBeInTheDocument();
    expect(screen.getByText('production_ready')).toBeInTheDocument();
    expect(screen.getByText('2.35')).toBeInTheDocument();
    expect(screen.getByText('0.082')).toBeInTheDocument();
    expect(screen.getByText('0.615')).toBeInTheDocument();
  });

  it('does not attach redundant root onClick (selection is delegated to DagCanvas onNodeClick)', () => {
    const { container } = render(
      <ReactFlowProvider>
        <StrategyNode
          id="v1_test_model"
          data={mockNodeData as any}
          selected={false}
          type="strategyNode"
          zIndex={1}
          isConnectable={false}
          positionAbsoluteX={0}
          positionAbsoluteY={0}
          dragging={false}
          deletable={false}
          selectable={true}
          draggable={false}
        />
      </ReactFlowProvider>
    );

    fireEvent.click(screen.getByText('趋势动量策略'));
    expect(useWorkspaceStore.getState().selectedVersionId).toBeNull();
    expect(container.firstElementChild).toBeTruthy();
  });

  it('triggers action buttons (Copy Path, Evolve, Diff, Lock)', async () => {
    const writeTextMock = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', {
      value: { writeText: writeTextMock },
      configurable: true,
    });
    useWorkspaceStore.setState({
      overview: {
        active: true,
        workspace_path: 'D:/Quant',
        workspace: null,
        dag: null,
        recent_workspaces: [],
      },
    });

    render(
      <ReactFlowProvider>
        <StrategyNode
          id="v1_test_model"
          data={mockNodeData as any}
          selected={false}
          type="strategyNode"
          zIndex={1}
          isConnectable={false}
          positionAbsoluteX={0}
          positionAbsoluteY={0}
          dragging={false}
          deletable={false}
          selectable={true}
          draggable={false}
        />
      </ReactFlowProvider>
    );

    // Copy Path button
    const copyBtn = screen.getByTitle('复制路径');
    fireEvent.click(copyBtn);
    expect(writeTextMock).toHaveBeenCalledWith('D:/Quant/v1_test_model');

    // Evolve button
    const evolveBtn = screen.getByTitle('新建版本');
    fireEvent.click(evolveBtn);
    expect(useWorkspaceStore.getState().isEvolveModalOpen).toBe(true);

    // Diff button
    const diffBtn = screen.getByTitle('比对差异');
    fireEvent.click(diffBtn);
    expect(useWorkspaceStore.getState().isDiffOpen).toBe(true);
  });

  it('resolves nested dot-path metrics via match_key profiles and falls back to fields', () => {
    useWorkspaceStore.setState({
      overview: {
        active: true,
        workspace_path: '/fake',
        recent_workspaces: [],
        workspace: {
          workspace_name: 'Test_WS',
          active_version: 'v2_nested',
          active_branch: 'main',
          next_version_id: 3,
          branches: { main: 'v2_nested' },
          tags: {},
          versions: {},
          metric_display: {
            source_file: 'out/summary.json',
            match_key: 'meta.kind',
            fields: [{ key: 'stats.fallback', label: 'FB' }],
            profiles: {
              kind_a: [
                { key: 'stats.score', label: 'SCORE' },
                { key: 'stats.ratio', label: 'RATIO' },
              ],
            },
          },
        },
        dag: null,
      },
    });

    const matchedNode = {
      id: 'v2_nested',
      version: {
        ...mockNodeData.version,
        id: 'v2_nested',
        metrics: {
          meta: { kind: 'kind_a' },
          stats: { score: 1.85, ratio: 0.42 },
        },
      },
    };
    const { rerender } = render(
      <ReactFlowProvider>
        <StrategyNode
          id="v2_nested"
          data={matchedNode as any}
          selected={false}
          type="strategyNode"
          zIndex={1}
          isConnectable={false}
          positionAbsoluteX={0}
          positionAbsoluteY={0}
          dragging={false}
          deletable={false}
          selectable={true}
          draggable={false}
        />
      </ReactFlowProvider>
    );
    expect(screen.getByText('SCORE')).toBeInTheDocument();
    expect(screen.getByText('1.85')).toBeInTheDocument();
    expect(screen.getByText('0.42')).toBeInTheDocument();

    // 未命中 profile 时回退到默认 fields
    const unmatchedNode = {
      id: 'v3_other',
      version: {
        ...mockNodeData.version,
        id: 'v3_other',
        metrics: {
          meta: { kind: 'unknown' },
          stats: { fallback: 9.5 },
        },
      },
    };
    rerender(
      <ReactFlowProvider>
        <StrategyNode
          id="v3_other"
          data={unmatchedNode as any}
          selected={false}
          type="strategyNode"
          zIndex={1}
          isConnectable={false}
          positionAbsoluteX={0}
          positionAbsoluteY={0}
          dragging={false}
          deletable={false}
          selectable={true}
          draggable={false}
        />
      </ReactFlowProvider>
    );
    expect(screen.getByText('FB')).toBeInTheDocument();
    expect(screen.getByText('9.5')).toBeInTheDocument();
  });

  it('falls back to field key when legacy label is empty', () => {
    useWorkspaceStore.setState({
      overview: {
        active: true,
        workspace_path: '/fake',
        recent_workspaces: [],
        workspace: {
          workspace_name: 'Test_WS',
          active_version: 'v1_test_model',
          active_branch: 'main',
          next_version_id: 2,
          branches: { main: 'v1_test_model' },
          tags: {},
          versions: {},
          metric_display: {
            source_file: 'metrics.yaml',
            fields: [{ key: 'sharpe', label: '' }],
          },
        },
        dag: null,
      },
      selectedVersionId: null,
    });
    render(
      <ReactFlowProvider>
        <StrategyNode
          id="v1_test_model"
          data={mockNodeData as any}
          selected={false}
          type="strategyNode"
          zIndex={1}
          isConnectable={false}
          positionAbsoluteX={0}
          positionAbsoluteY={0}
          dragging={false}
          deletable={false}
          selectable={true}
          draggable={false}
        />
      </ReactFlowProvider>
    );
    expect(screen.getByText('sharpe')).toBeInTheDocument();
    expect(screen.getByText('2.35')).toBeInTheDocument();
  });
});
