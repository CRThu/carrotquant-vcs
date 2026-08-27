import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { MergeModal } from '../features/modals/MergeModal';
import { useWorkspaceStore } from '../store/workspaceStore';
import * as api from '../api/client';

vi.mock('../api/client');

const mockOverview = {
  active: true,
  workspace_path: '/fake',
  recent_workspaces: [],
  workspace: {
    workspace_name: 'Test_WS',
    active_version: 'v1',
    active_branch: 'main',
    next_version_id: 4,
    branches: { main: 'v1', 'feature/rsi': 'v2', 'feature/boll': 'v3' },
    tags: {},
    versions: {
      v1: { parents: [], branch: 'main', title: 'Base', created_at: '2026-08-27 10:00:00', summary: 'Base' },
      v2: { parents: ['v1'], branch: 'feature/rsi', title: 'RSI', created_at: '2026-08-27 10:30:00', summary: 'RSI' },
      v3: { parents: ['v1'], branch: 'feature/boll', title: 'Boll', created_at: '2026-08-27 11:00:00', summary: 'Boll' },
    },
  },
  dag: null,
};

describe('UI: MergeModal Component', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useWorkspaceStore.setState({
      overview: mockOverview as any,
      isMergeModalOpen: true,
      selectedVersionId: 'v2',
    });
  });

  it('renders merge modal header and allows toggling parent versions', () => {
    render(<MergeModal />);

    expect(screen.getByText('分支合并')).toBeInTheDocument();
    expect(screen.getAllByText('v2').length).toBeGreaterThan(0);
    expect(screen.getAllByText('v3').length).toBeGreaterThan(0);

    // Toggle parent v3
    const v3Elements = screen.getAllByText('v3');
    fireEvent.click(v3Elements[0]);
    expect(screen.getByText('创建合并版本')).toBeInTheDocument();
  });

  it('validates and submits merge request', async () => {
    (api.mergeVersions as any).mockResolvedValueOnce({
      version_id: 'v4_combo_test',
    });

    render(<MergeModal />);

    const nameInput = screen.getByPlaceholderText('如 combo_merge 或 rsi_atr');
    fireEvent.change(nameInput, { target: { value: 'combo_test' } });

    const titleInput = screen.getByPlaceholderText('如 多分支合并：双均线 + RSI 震荡过滤');
    fireEvent.change(titleInput, { target: { value: '双均线+RSI合并模型' } });

    const submitBtn = screen.getByText('创建合并版本');
    fireEvent.click(submitBtn);

    await waitFor(() => {
      expect(api.mergeVersions).toHaveBeenCalledWith(
        expect.objectContaining({
          name: 'combo_test',
          title: '双均线+RSI合并模型',
        })
      );
    });
  });

  it('closes modal when cancel or close button is clicked', () => {
    render(<MergeModal />);

    const cancelBtn = screen.getByText('取消');
    fireEvent.click(cancelBtn);

    expect(useWorkspaceStore.getState().isMergeModalOpen).toBe(false);
  });
});
