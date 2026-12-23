import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/react';
import { DiffWindow } from '../features/diff/DiffWindow';
import { TableDiffView } from '../features/diff/TableDiffView';
import { useWorkspaceStore } from '../store/workspaceStore';
import { DiffResponse } from '../types';

vi.mock('@monaco-editor/react', () => ({
  DiffEditor: () => <div data-testid="mock-monaco-diff">Monaco Diff View</div>,
  Editor: () => <div data-testid="mock-monaco-editor">Monaco Editor</div>,
}));

const mockDiffData: DiffResponse = {
  base_version: 'v1',
  target_version: 'v2',
  changed_files: [
    {
      path: 'src/strategy.py',
      status: 'modified',
      is_binary: false,
      base_size: 100,
      target_size: 120,
    },
    {
      path: 'config/params.yaml',
      status: 'modified',
      is_binary: false,
      base_size: 50,
      target_size: 60,
    },
    {
      path: 'artifacts/curve.png',
      status: 'added',
      is_binary: true,
      base_size: 0,
      target_size: 5000,
    },
  ],
  file_diff: {
    path: 'src/strategy.py',
    language: 'python',
    is_binary: false,
    base_content: 'class Strategy:\n    pass\n',
    target_content: 'class Strategy:\n    def __init__(self):\n        pass\n',
  },
};

describe('UI: DiffWindow & Views', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useWorkspaceStore.setState({
      isDiffOpen: true,
      diffBaseId: 'v1',
      diffTargetId: 'v2',
      diffMode: 'source',
      diffData: mockDiffData,
      selectedDiffFile: 'src/strategy.py',
      isDiffLoading: false,
      overview: {
        active: true,
        workspace_path: '/fake',
        recent_workspaces: [],
        workspace: {
          workspace_name: 'Test_WS',
          active_version: 'v1',
          active_branch: 'main',
          next_version_id: 3,
          branches: { main: 'v1', 'feature/rsi': 'v2' },
          tags: {},
          versions: {
            v1: { parents: [], branch: 'main', title: 'Base', created_at: '2026-08-27 10:00:00', summary: 'Base' },
            v2: { parents: ['v1'], branch: 'feature/rsi', title: 'RSI', created_at: '2026-08-27 10:30:00', summary: 'RSI' },
          },
        },
        dag: null,
      },
    });
  });

  it('renders diff window file list and view mode toggles', () => {
    render(<DiffWindow />);

    expect(screen.getByText('代码对比')).toBeInTheDocument();
    expect(screen.getByText('参数配置')).toBeInTheDocument();
    expect(screen.getByText('图表产物')).toBeInTheDocument();
    expect(screen.getByText('src/strategy.py')).toBeInTheDocument();
    expect(screen.getByText('config/params.yaml')).toBeInTheDocument();
    expect(screen.getByText('artifacts/curve.png')).toBeInTheDocument();

    expect(screen.getByTestId('mock-monaco-diff')).toBeInTheDocument();
  });

  it('switches diff view modes (source / table / image)', () => {
    render(<DiffWindow />);

    const tableModeBtn = screen.getByText('参数配置');
    fireEvent.click(tableModeBtn);
    expect(useWorkspaceStore.getState().diffMode).toBe('table');

    const imageModeBtn = screen.getByText('图表产物');
    fireEvent.click(imageModeBtn);
    expect(useWorkspaceStore.getState().diffMode).toBe('image');
  });

  it('selects a different file from the changed files list', () => {
    render(<DiffWindow />);

    const yamlFileItem = screen.getByText('config/params.yaml');
    fireEvent.click(yamlFileItem);

    expect(useWorkspaceStore.getState().selectedDiffFile).toBe('config/params.yaml');
  });

  it('closes diff window on close button click', () => {
    render(<DiffWindow />);

    const closeBtn = screen.getByTitle('关闭 (Esc)');
    fireEvent.click(closeBtn);

    expect(useWorkspaceStore.getState().isDiffOpen).toBe(false);
  });

  it('renders TableDiffView statuses: added, deleted, modified (+/-), and unchanged', () => {
    render(
      <TableDiffView
        filename="artifacts/metrics.yaml"
        baseContent={'keep: 1\nremoved: 2\nup: 10\ndown: 20\n'}
        targetContent={'keep: 1\nadded: 3\nup: 15\ndown: 12\n'}
      />
    );
    expect(screen.getByText('新增')).toBeInTheDocument();
    expect(screen.getByText('删除')).toBeInTheDocument();
    expect(screen.getByText('一致')).toBeInTheDocument();
    expect(screen.getAllByText('变更').length).toBe(2);
    expect(screen.getByText('+5.0000')).toBeInTheDocument();
    expect(screen.getByText('-8.0000')).toBeInTheDocument();
  });
});
