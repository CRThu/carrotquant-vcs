import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { VersionDetailSidebar } from '../components/VersionDetailSidebar';
import { useWorkspaceStore } from '../store/workspaceStore';
import * as api from '../api/client';

vi.mock('../api/client', () => ({
  getVersionFiles: vi.fn(),
  updateVersionMeta: vi.fn(),
  setTag: vi.fn(),
  deleteTag: vi.fn(),
  getWorkspaceOverview: vi.fn(),
  extractErrorMessage: vi.fn((err: any) => err?.message || 'Error'),
}));

describe('UI: VersionDetailSidebar Actions & Tags & Metadata', () => {
  const mockVersion = {
    id: 'v2',
    meta: {
      dir: 'rsi_adaptive',
      title: 'RSI 自适应策略',
      summary: '初始描述摘要',
      branch: 'feature/rsi',
      parents: ['v1'],
      created_at: '2026-08-27 10:00:00',
    },
    is_locked: false,
    is_active: false,
    tags: ['candidate'],
    metrics: { sharpe: 2.15, maxdd: 0.082, win_rate: 0.615 },
    files: [
      { name: 'strategy.py', path: 'src/strategy.py', is_dir: false, size: 1024, is_binary: false },
      { name: 'curve.png', path: 'artifacts/curve.png', is_dir: false, size: 2048, is_binary: true },
    ],
  };

  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(api.getVersionFiles).mockResolvedValue(mockVersion.files as any);
    useWorkspaceStore.setState({
      selectedVersion: mockVersion as any,
      selectedVersionId: 'v2',
      openDiff: vi.fn(),
      setEvolveModalOpen: vi.fn(),
      openDeleteModal: vi.fn(),
      toggleLock: vi.fn(),
      activateVersion: vi.fn(),
      loadOverview: vi.fn(),
      selectVersion: vi.fn(),
    });
  });

  it('renders metadata, metrics, and file tree', async () => {
    render(<VersionDetailSidebar />);

    expect(screen.getByText('v2')).toBeInTheDocument();
    expect(screen.getAllByText('rsi_adaptive').length).toBeGreaterThanOrEqual(1);
    expect(screen.getByText('RSI 自适应策略')).toBeInTheDocument();
    expect(screen.getByText('candidate')).toBeInTheDocument();

    await waitFor(() => {
      expect(screen.getByText('src/strategy.py')).toBeInTheDocument();
      expect(screen.getByText('artifacts/curve.png')).toBeInTheDocument();
    });
  });

  it('handles metadata edit and save flow', async () => {
    vi.mocked(api.updateVersionMeta).mockResolvedValue(mockVersion as any);
    render(<VersionDetailSidebar />);

    // Click edit button
    const editBtn = screen.getByText('编辑');
    fireEvent.click(editBtn);

    // Inputs appear
    const titleInput = screen.getByDisplayValue('RSI 自适应策略');
    fireEvent.change(titleInput, { target: { value: 'RSI 更新后标题' } });

    // Save
    const saveBtn = screen.getByText('保存');
    fireEvent.click(saveBtn);

    await waitFor(() => {
      expect(api.updateVersionMeta).toHaveBeenCalledWith('v2', {
        title: 'RSI 更新后标题',
        summary: '初始描述摘要',
      });
    });
  });

  it('allows editing title/summary when unchanged dir equals reserved logical id v1', async () => {
    const v1Fallback = {
      ...mockVersion,
      id: 'v1',
      meta: { ...mockVersion.meta, dir: 'v1' },
    };
    useWorkspaceStore.setState({ selectedVersion: v1Fallback as any, selectedVersionId: 'v1' });
    vi.mocked(api.updateVersionMeta).mockResolvedValue(v1Fallback as any);
    render(<VersionDetailSidebar />);

    fireEvent.click(screen.getByText('编辑'));
    fireEvent.change(screen.getByDisplayValue('RSI 自适应策略'), {
      target: { value: '保留目录名仅改标题' },
    });
    fireEvent.click(screen.getByText('保存'));

    await waitFor(() => {
      expect(api.updateVersionMeta).toHaveBeenCalledWith('v1', {
        title: '保留目录名仅改标题',
        summary: '初始描述摘要',
      });
    });
  });

  it('allows changing version branch via dropdown when branch changes', async () => {
    useWorkspaceStore.setState({
      overview: {
        active: true,
        workspace_path: 'D:/Quant',
        workspace: {
          name: 'demo',
          active_version: 'v2',
          active_branch: 'feature/rsi',
          next_version_id: 3,
          branches: { main: 'v1', 'feature/rsi': 'v2' },
          tags: {},
          versions: {},
        },
        dag: null,
        recent_workspaces: [],
      },
    });
    vi.mocked(api.updateVersionMeta).mockResolvedValue({
      ...mockVersion,
      meta: { ...mockVersion.meta, branch: 'main' },
    } as any);
    render(<VersionDetailSidebar />);

    fireEvent.click(screen.getByText('编辑'));
    fireEvent.change(screen.getByLabelText('所属分支'), { target: { value: 'main' } });
    fireEvent.click(screen.getByText('保存'));

    await waitFor(() => {
      expect(api.updateVersionMeta).toHaveBeenCalledWith('v2', {
        branch: 'main',
        title: 'RSI 自适应策略',
        summary: '初始描述摘要',
      });
    });
  });

  it('handles tag creation and deletion', async () => {
    vi.mocked(api.setTag).mockResolvedValue(undefined);
    vi.mocked(api.deleteTag).mockResolvedValue(undefined);

    render(<VersionDetailSidebar />);

    // Add tag flow
    const addTagBtn = screen.getByText('添加');
    fireEvent.click(addTagBtn);

    const tagInput = screen.getByPlaceholderText('标签名称');
    fireEvent.change(tagInput, { target: { value: 'best_model' } });

    const confirmBtn = screen.getByText('确认');
    fireEvent.click(confirmBtn);

    await waitFor(() => {
      expect(api.setTag).toHaveBeenCalledWith('best_model', 'v2');
    });

    // Delete tag flow
    const tagBadge = screen.getByText('candidate');
    const deleteTagBtn = tagBadge.querySelector('button');
    if (deleteTagBtn) {
      fireEvent.click(deleteTagBtn);
      await waitFor(() => {
        expect(api.deleteTag).toHaveBeenCalledWith('candidate');
      });
    }
  });

  it('handles action buttons (Copy Path, Open Diff for file, Activate, Delete)', async () => {
    const openDiffMock = vi.fn();
    const activateMock = vi.fn();
    const deleteMock = vi.fn();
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
      openDiff: openDiffMock,
      activateVersion: activateMock,
      openDeleteModal: deleteMock,
    });

    render(<VersionDetailSidebar />);

    // Copy Path
    const copyBtn = screen.getByText('复制路径');
    fireEvent.click(copyBtn);
    await waitFor(() => {
      expect(writeTextMock).toHaveBeenCalledWith('D:/Quant/rsi_adaptive');
    });

    // Click file to open diff
    await waitFor(() => {
      expect(screen.getByText('src/strategy.py')).toBeInTheDocument();
    });
    fireEvent.click(screen.getByText('src/strategy.py'));
    expect(openDiffMock).toHaveBeenCalledWith('v1', 'v2', 'src/strategy.py');

    // Activate version
    const activateBtn = screen.getByText('设为当前');
    fireEvent.click(activateBtn);
    expect(activateMock).toHaveBeenCalledWith('v2');

    // Delete version
    const deleteBtn = screen.getByText('移入回收站');
    fireEvent.click(deleteBtn);
    expect(deleteMock).toHaveBeenCalledWith('v2');
  });
});
