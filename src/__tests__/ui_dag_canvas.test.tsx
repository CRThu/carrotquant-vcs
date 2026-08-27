import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/react';
import { DagCanvas } from '../features/dag/DagCanvas';
import { useWorkspaceStore } from '../store/workspaceStore';
import { WorkspaceOverview } from '../types';

// Mock xyflow resize observer and fitView
vi.mock('@xyflow/react', async () => {
  const actual = await vi.importActual<any>('@xyflow/react');
  return {
    ...actual,
    useReactFlow: () => ({
      fitView: vi.fn(),
      setViewport: vi.fn(),
      getViewport: () => ({ x: 0, y: 0, zoom: 1 }),
    }),
    ReactFlow: ({ children, nodes, edges }: any) => (
      <div data-testid="react-flow-mock" data-nodes-count={nodes?.length} data-edges-count={edges?.length}>
        {children}
        {nodes?.map((n: any) => (
          <div key={n.id} data-testid={`node-${n.id}`}>
            {n.data?.version?.meta?.title || n.id}
          </div>
        ))}
      </div>
    ),
  };
});

const mockOverview: WorkspaceOverview = {
  active: true,
  workspace_path: '/fake/workspace',
  recent_workspaces: ['/fake/workspace'],
  workspace: {
    workspace_name: 'Alpha_Test_WS',
    active_version: 'v1',
    active_branch: 'main',
    next_version_id: 3,
    branches: {
      main: 'v1',
      'feature/test': 'v2',
    },
    tags: {},
    versions: {
      v1: {
        parents: [],
        branch: 'main',
        title: 'Strategy Baseline',
        created_at: '2026-08-27 10:00:00',
        summary: 'Base',
      },
      v2: {
        parents: ['v1'],
        branch: 'feature/test',
        title: 'Feature Branch',
        created_at: '2026-08-27 11:00:00',
        summary: 'Test',
      },
    },
  },
  dag: {
    nodes: [
      {
        id: 'v1',
        type: 'strategyNode',
        position: { x: 0, y: 0 },
        data: {
          id: 'v1',
          version: {
            id: 'v1',
            meta: {
              parents: [],
              branch: 'main',
              title: 'Strategy Baseline',
              created_at: '2026-08-27 10:00:00',
              summary: 'Base',
            },
            is_locked: false,
            is_active: true,
            tags: [],
          },
        },
      },
      {
        id: 'v2',
        type: 'strategyNode',
        position: { x: 0, y: 0 },
        data: {
          id: 'v2',
          version: {
            id: 'v2',
            meta: {
              parents: ['v1'],
              branch: 'feature/test',
              title: 'Feature Branch',
              created_at: '2026-08-27 11:00:00',
              summary: 'Test',
            },
            is_locked: false,
            is_active: false,
            tags: [],
          },
        },
      },
    ],
    edges: [
      {
        id: 'e1',
        source: 'v1',
        target: 'v2',
        label: undefined,
        animated: false,
      },
    ],
  },
};

describe('UI: DagCanvas & Layout Switcher', () => {
  beforeEach(() => {
    useWorkspaceStore.setState({
      overview: mockOverview,
      searchQuery: '',
      selectedVersionId: null,
    });
  });

  it('renders DagCanvas with layout switcher and node elements', () => {
    render(<DagCanvas />);

    expect(screen.getByLabelText('分支泳道视图')).toBeInTheDocument();
    expect(screen.getByLabelText('紧凑拓扑视图')).toBeInTheDocument();
    expect(screen.getByLabelText('重置排版')).toBeInTheDocument();

    expect(screen.getByTestId('node-v1')).toBeInTheDocument();
    expect(screen.getByTestId('node-v2')).toBeInTheDocument();
  });

  it('switches between lane and compact layout modes on click', () => {
    render(<DagCanvas />);

    const compactBtn = screen.getByLabelText('紧凑拓扑视图');
    fireEvent.click(compactBtn);
    expect(compactBtn).toHaveClass('text-emerald-300');

    const laneBtn = screen.getByLabelText('分支泳道视图');
    fireEvent.click(laneBtn);
    expect(laneBtn).toHaveClass('text-emerald-300');
  });

  it('triggers reset layout button without throwing', () => {
    render(<DagCanvas />);

    const resetBtn = screen.getByLabelText('重置排版');
    fireEvent.click(resetBtn);

    expect(screen.getByTestId('react-flow-mock')).toBeInTheDocument();
  });

  it('allows filtering by clicking branch pills and toggling collapse', () => {
    render(<DagCanvas />);

    const branchFilterBtn = screen.getByTitle('点击过滤 feature/test');
    expect(branchFilterBtn).toBeInTheDocument();

    fireEvent.click(branchFilterBtn);
    expect(useWorkspaceStore.getState().searchQuery).toBe('feature/test');

    // Test collapse toggle
    const collapseToggle = screen.getByTitle('折叠分支列表');
    fireEvent.click(collapseToggle);

    // After collapse, branch button is hidden
    expect(screen.queryByTitle('点击过滤 feature/test')).not.toBeInTheDocument();

    // Expand again
    const expandToggle = screen.getByTitle('展开分支列表');
    fireEvent.click(expandToggle);
    expect(screen.getByTitle('点击过滤 feature/test')).toBeInTheDocument();
  });

  it('supports collapsing and expanding the minimap with [-] and [+] controls', () => {
    render(<DagCanvas />);

    const collapseBtn = screen.getByLabelText('折叠小地图');
    expect(collapseBtn).toBeInTheDocument();

    fireEvent.click(collapseBtn);

    const expandBtn = screen.getByLabelText('展开小地图');
    expect(expandBtn).toBeInTheDocument();
    expect(screen.queryByLabelText('折叠小地图')).not.toBeInTheDocument();

    fireEvent.click(expandBtn);
    expect(screen.getByLabelText('折叠小地图')).toBeInTheDocument();
  });
});
