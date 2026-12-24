import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { EvolveModal } from '../features/modals/EvolveModal';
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

describe('UI: Unified Version Creation & Multi-Parent Merge (EvolveModal)', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useWorkspaceStore.setState({
      overview: mockOverview as any,
      isEvolveModalOpen: true,
      selectedVersionId: 'v2',
    });
  });

  it('renders unified modal, toggles parent versions into merge mode', () => {
    render(<EvolveModal />);

    expect(screen.getByText('新建版本')).toBeInTheDocument();
    expect(screen.getAllByText('v2').length).toBeGreaterThan(0);
    expect(screen.getAllByText('v3').length).toBeGreaterThan(0);

    // Toggle parent v3 to make it a multi-parent merge (v2 + v3)
    const v3Btn = screen.getByRole('button', { name: /v3/i });
    fireEvent.click(v3Btn);

    // 应该自适应进入多父合并模式
    expect(screen.getByText('分支合并')).toBeInTheDocument();
    expect(screen.getByText(/代码基础来源/i)).toBeInTheDocument();
  });

  it('validates and submits merge request in multi-parent mode', async () => {
    (api.mergeVersions as any).mockResolvedValueOnce({
      id: 'v4',
    });

    render(<EvolveModal />);

    // Toggle v3 to make it multi-parent
    const v3Btn = screen.getByRole('button', { name: /v3/i });
    fireEvent.click(v3Btn);

    const nameInput = screen.getByPlaceholderText('策略名称');
    fireEvent.change(nameInput, { target: { value: 'combo_test' } });

    const titleInput = screen.getByPlaceholderText('策略标题');
    fireEvent.change(titleInput, { target: { value: '双均线+RSI合并模型' } });

    const submitBtn = screen.getByText('创建版本');
    fireEvent.click(submitBtn);

    await waitFor(() => {
      expect(api.mergeVersions).toHaveBeenCalledWith(
        expect.objectContaining({
          name: 'combo_test',
          title: '双均线+RSI合并模型',
          parents: expect.arrayContaining(['v2', 'v3']),
        })
      );
    });
  });

  it('closes modal when cancel button is clicked', () => {
    render(<EvolveModal />);

    const cancelBtn = screen.getByText('取消');
    fireEvent.click(cancelBtn);

    expect(useWorkspaceStore.getState().isEvolveModalOpen).toBe(false);
  });

  it('filters parent versions by search query and supports chips removal', () => {
    render(<EvolveModal />);

    // 默认当前选中卡片为 v2
    expect(screen.getByText('当前卡片')).toBeInTheDocument();

    // 搜索 boll
    const searchInput = screen.getByPlaceholderText('搜索版本或分支...');
    fireEvent.change(searchInput, { target: { value: 'boll' } });

    expect(screen.getByText('v3')).toBeInTheDocument();
    expect(screen.queryByText('v1')).not.toBeInTheDocument();

    // 清空搜索输入框
    fireEvent.change(searchInput, { target: { value: '' } });

    // 测试移除 Chip
    const removeChipBtn = screen.getByTitle('移除此父版本');
    fireEvent.click(removeChipBtn);

    expect(screen.getByText(/初始版本（不继承前序代码）/)).toBeInTheDocument();
    expect(screen.getByText('初始版本')).toBeInTheDocument();
  });

  it('resets isSubmitting when reopened after sessionEpoch changes mid-submit', async () => {
    let resolveCreate!: (v: any) => void;
    (api.createVersion as any).mockImplementationOnce(
      () => new Promise((resolve) => { resolveCreate = resolve; })
    );

    render(<EvolveModal />);

    fireEvent.change(screen.getByPlaceholderText('策略名称'), { target: { value: 'epoch_test' } });
    fireEvent.change(screen.getByPlaceholderText('策略标题'), { target: { value: 'Epoch Test' } });
    const submitBtn = screen.getByRole('button', { name: '创建版本' });
    fireEvent.click(submitBtn);

    await waitFor(() => {
      expect(submitBtn).toBeDisabled();
    });

    // 模拟提交过程中切换工作区导致 sessionEpoch 递增，然后关闭并重开弹窗
    const prevEpoch = useWorkspaceStore.getState().sessionEpoch;
    useWorkspaceStore.setState({ sessionEpoch: prevEpoch + 1, isEvolveModalOpen: false });
    resolveCreate({ id: 'v4' });

    await waitFor(() => {
      expect(useWorkspaceStore.getState().isEvolveModalOpen).toBe(false);
    });

    useWorkspaceStore.setState({ isEvolveModalOpen: true });
    await waitFor(() => {
      expect(screen.getByRole('button', { name: '创建版本' })).not.toBeDisabled();
    });
  });
});
