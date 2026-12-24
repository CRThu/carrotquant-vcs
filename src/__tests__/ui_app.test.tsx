import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen } from '@testing-library/react';
import { App } from '../App';
import { useWorkspaceStore } from '../store/workspaceStore';
import * as api from '../api/client';

vi.mock('../api/client', () => ({
  getWorkspaceOverview: vi.fn(),
  openWorkspace: vi.fn(),
  reindexWorkspace: vi.fn(),
  getVersion: vi.fn().mockImplementation(async (id: string) => ({
    id,
    name: id,
    meta: {
      name: id,
      title: '测试策略',
      description: '测试策略描述',
      created_at: '2026-08-27',
      branch: 'main',
      parents: [],
    },
    is_locked: false,
    is_active: true,
    tags: [],
    metrics: { sharpe: 2.1 },
    files: [],
  })),
  getVersionFiles: vi.fn().mockResolvedValue([]),
  getFileContent: vi.fn().mockResolvedValue(''),
  getDiff: vi.fn().mockResolvedValue(null),
  getPreviewSessionError: vi.fn().mockReturnValue(null),
  extractErrorMessage: vi.fn((err: any) => err?.message || 'Error'),
}));

describe('UI: Root App Component', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(api.getPreviewSessionError).mockReturnValue(null);
    useWorkspaceStore.setState({
      overview: null,
      isLoading: false,
      error: null,
      selectedVersionId: null,
      selectedVersion: null,
      isDiffOpen: false,
      isEvolveModalOpen: false,
      isTrashModalOpen: false,
      isSettingsModalOpen: false,
      isDeleteModalOpen: false,
    });
  });

  it('renders loading state when isLoading is true and overview is not loaded', () => {
    vi.mocked(api.getWorkspaceOverview).mockReturnValue(new Promise(() => {}));
    useWorkspaceStore.setState({ isLoading: true, overview: null });
    render(<App />);
    expect(screen.getByText('正在加载工作区...')).toBeInTheDocument();
  });

  it('renders EmptyState when workspace is not active', async () => {
    const mockOverview = {
      active: false,
      workspace: {
        path: '',
        name: '',
        branches: {},
        tags: {},
        metrics_source: '',
        active_version: null,
        total_versions: 0,
      },
      dag: { nodes: [], edges: [] },
    };

    vi.mocked(api.getWorkspaceOverview).mockResolvedValue(mockOverview as any);

    render(<App />);
    expect(await screen.findByText('打开工作区')).toBeInTheDocument();
  });

  it('renders DagCanvas and VersionDetailSidebar when workspace is active', async () => {
    const mockActiveOverview = {
      active: true,
      workspace: {
        path: '/test/workspace',
        name: 'CTA_Strategy',
        branches: { main: 'v1_test' },
        tags: {},
        metrics_source: 'artifacts/metrics.yaml',
        active_version: 'v1_test',
        total_versions: 1,
      },
      dag: {
        nodes: [
          {
            id: 'v1_test',
            name: 'v1_test',
            branch: 'main',
            parents: [],
            is_locked: false,
            is_active: true,
            tags: [],
            metrics: { sharpe: 2.1 },
          },
        ],
        edges: [],
      },
    };

    vi.mocked(api.getWorkspaceOverview).mockResolvedValue(mockActiveOverview as any);
    await useWorkspaceStore.getState().loadOverview();

    render(<App />);

    expect(await screen.findByText('CarrotQuant VCS')).toBeInTheDocument();
  });

  it('preserves startup previewSessionError across initial loadOverview', async () => {
    const sessionMsg = '预览会话 Cookie 初始化失败（图片与 HTML 产物可能无法显示）: HTTP 500';
    vi.mocked(api.getPreviewSessionError).mockReturnValue(sessionMsg);
    vi.mocked(api.getWorkspaceOverview).mockResolvedValue({
      active: false,
      workspace: null,
      dag: null,
      recent_workspaces: [],
    } as any);
    useWorkspaceStore.setState({ error: sessionMsg });

    render(<App />);

    expect(await screen.findByText('打开工作区')).toBeInTheDocument();
    expect(screen.getByRole('alert')).toHaveTextContent(sessionMsg);
  });
});
