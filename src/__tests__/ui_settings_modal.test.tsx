import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { SettingsModal } from '../features/settings/SettingsModal';
import { useWorkspaceStore } from '../store/workspaceStore';
import * as api from '../api/client';

vi.mock('../api/client', () => ({
  browseDirectories: vi.fn().mockResolvedValue({
    current_path: 'D:/Projects',
    parent_path: 'D:/',
    drives: ['C:', 'D:'],
    entries: [{ name: 'Alpha', path: 'D:/Projects/Alpha', is_dir: true }],
  }),
  updateWorkspaceConfig: vi.fn().mockResolvedValue({}),
  removeRecentWorkspace: vi.fn().mockResolvedValue([]),
  clearAllLocks: vi.fn().mockResolvedValue(3),
  getWorkspaceOverview: vi.fn().mockResolvedValue({ active: true }),
  reindexWorkspace: vi.fn().mockResolvedValue({
    scanned_count: 5,
    fixed_nodes: 1,
    cleaned_broken_references: [],
  }),
  getPreviewSessionError: vi.fn().mockReturnValue(null),
  extractErrorMessage: vi.fn((err: any) => err?.message || 'Error'),
}));

describe('UI: SettingsModal Component (4 Tabs & Actions & In-Modal Confirm)', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useWorkspaceStore.setState({
      isSettingsModalOpen: true,
      overview: {
        active: true,
        workspace_path: 'D:/Quant_Strategies',
        workspace: {
          workspace_name: 'CTA_Portfolio',
          active_version: 'v1_base',
          active_branch: 'main',
          next_version_id: 2,
          branches: { main: 'v1_base' },
          tags: {},
          versions: {},
          metric_display: {
            source_file: 'artifacts/metrics.yaml',
            fields: [{ key: 'sharpe', label: 'Sharpe' }],
          },
        },
        dag: null,
        recent_workspaces: [],
      },
    });
  });

  it('switches between all 4 tabs: Workspace, Metrics, Global, and Danger Zone', async () => {
    render(<SettingsModal />);

    expect(screen.getByText('设置中心')).toBeInTheDocument();
    expect(screen.getByText('打开/切换工作区')).toBeInTheDocument();

    // Switch to 展示指标
    fireEvent.click(screen.getByRole('button', { name: '展示指标' }));
    expect(screen.getByText('指标文件路径')).toBeInTheDocument();

    // Switch to 偏好设置
    fireEvent.click(screen.getByRole('button', { name: '偏好设置' }));
    expect(screen.getByText('界面主题')).toBeInTheDocument();

    // Switch to 危险区
    fireEvent.click(screen.getByRole('button', { name: '危险区' }));
    expect(screen.getByText('危险操作区 (Danger Zone)')).toBeInTheDocument();
    expect(screen.getByText('清除全库版本锁定')).toBeInTheDocument();
  });

  it('triggers workspace switch and updates workspace name', async () => {
    const openWorkspaceSpy = vi.fn().mockResolvedValue({
      workspace: { workspace_name: 'New_CTA_Portfolio' },
    });
    useWorkspaceStore.setState({ openWorkspace: openWorkspaceSpy });

    render(<SettingsModal />);
    const switchBtn = screen.getByRole('button', { name: '打开' });
    fireEvent.click(switchBtn);

    await waitFor(() => {
      expect(openWorkspaceSpy).toHaveBeenCalledWith('D:/Quant_Strategies');
      expect(screen.getByDisplayValue('New_CTA_Portfolio')).toBeInTheDocument();
    });
  });

  it('triggers close workspace from settings modal', async () => {
    const closeWorkspaceSpy = vi.fn().mockImplementation(async () => {
      useWorkspaceStore.setState({ isSettingsModalOpen: false });
    });
    useWorkspaceStore.setState({ closeWorkspace: closeWorkspaceSpy });

    render(<SettingsModal />);
    const closeWsBtn = screen.getByRole('button', { name: '关闭工作区' });
    fireEvent.click(closeWsBtn);

    expect(closeWorkspaceSpy).toHaveBeenCalled();
    expect(useWorkspaceStore.getState().isSettingsModalOpen).toBe(false);
  });

  it('triggers reindex from settings modal', async () => {
    render(<SettingsModal />);
    const reindexBtn = screen.getByRole('button', { name: '重建索引' });
    fireEvent.click(reindexBtn);

    await waitFor(() => {
      expect(api.reindexWorkspace).toHaveBeenCalled();
      expect(screen.getByText(/自愈扫描完成/)).toBeInTheDocument();
    });
  });

  it('saves metrics configuration including optional match_key and filters empty rows', async () => {
    render(<SettingsModal />);
    fireEvent.click(screen.getByRole('button', { name: '展示指标' }));

    fireEvent.change(screen.getByPlaceholderText('例如 meta.kind（未命中时回退默认字段）'), {
      target: { value: 'meta.kind' },
    });
    // 添加一个留空分组（保存时应被过滤）
    fireEvent.change(screen.getByPlaceholderText('新分组匹配值'), {
      target: { value: 'empty_group' },
    });
    fireEvent.click(screen.getByRole('button', { name: '添加分组' }));
    expect(screen.getByText('empty_group')).toBeInTheDocument();

    // 添加有效分组并填写字段
    fireEvent.change(screen.getByPlaceholderText('新分组匹配值'), {
      target: { value: 'group_x' },
    });
    fireEvent.click(screen.getByRole('button', { name: '添加分组' }));
    const keyInputs = screen.getAllByPlaceholderText('键名 / dot.path');
    const labelInputs = screen.getAllByPlaceholderText('标签');
    fireEvent.change(keyInputs[keyInputs.length - 1], { target: { value: ' stats.ratio ' } });
    fireEvent.change(labelInputs[labelInputs.length - 1], { target: { value: ' Ratio ' } });

    const saveMetricsBtn = screen.getByRole('button', { name: '保存指标设置' });
    fireEvent.click(saveMetricsBtn);

    await waitFor(() => {
      expect(api.updateWorkspaceConfig).toHaveBeenCalledWith(
        expect.objectContaining({
          metric_display: expect.objectContaining({
            match_key: 'meta.kind',
            profiles: {
              group_x: [{ key: 'stats.ratio', label: 'Ratio' }],
            },
          }),
        })
      );
      expect(screen.getByText('展示指标配置已保存')).toBeInTheDocument();
    });
  });

  it('resets metric config when switching to a workspace without metric_display', async () => {
    useWorkspaceStore.setState({
      isSettingsModalOpen: true,
      overview: {
        active: true,
        workspace_path: '/ws/a',
        recent_workspaces: [],
        workspace: {
          workspace_name: 'WS_A',
          active_version: 'v1',
          active_branch: 'main',
          next_version_id: 2,
          branches: { main: 'v1' },
          tags: {},
          versions: {},
          metric_display: {
            source_file: 'out/summary.json',
            match_key: 'meta.kind',
            fields: [{ key: 'score', label: 'Score' }],
          },
        },
        dag: null,
      },
    });
    const { rerender } = render(<SettingsModal />);
    fireEvent.click(screen.getByRole('button', { name: '展示指标' }));
    expect(screen.getByDisplayValue('meta.kind')).toBeInTheDocument();

    useWorkspaceStore.setState({
      overview: {
        active: true,
        workspace_path: '/ws/b',
        recent_workspaces: [],
        workspace: {
          workspace_name: 'WS_B',
          active_version: null,
          active_branch: 'main',
          next_version_id: 1,
          branches: { main: '' },
          tags: {},
          versions: {},
        },
        dag: null,
      },
    });
    rerender(<SettingsModal />);
    expect(screen.queryByDisplayValue('meta.kind')).not.toBeInTheDocument();
    expect(screen.queryByDisplayValue('artifacts/metrics.yaml')).not.toBeInTheDocument();
    expect(screen.getByPlaceholderText('相对路径；全部留空保存即关闭指标读取')).toHaveValue('');
  });

  it('blocks clearing metric_display when source_file is blank but other config remains', async () => {
    render(<SettingsModal />);
    fireEvent.click(screen.getByRole('button', { name: '展示指标' }));
    fireEvent.change(screen.getByDisplayValue('artifacts/metrics.yaml'), {
      target: { value: '   ' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存指标设置' }));

    await waitFor(() => {
      expect(api.updateWorkspaceConfig).not.toHaveBeenCalled();
      expect(
        screen.getByText(/请填写指标文件路径，或先清空字段、匹配键与分组后再保存清空配置/)
      ).toBeInTheDocument();
    });
  });

  it('blocks clearing metric_display when source_file is blank but an empty-row profile group exists', async () => {
    render(<SettingsModal />);
    fireEvent.click(screen.getByRole('button', { name: '展示指标' }));
    fireEvent.change(screen.getByDisplayValue('artifacts/metrics.yaml'), {
      target: { value: '   ' },
    });
    fireEvent.change(screen.getByDisplayValue('sharpe'), { target: { value: '' } });
    fireEvent.change(screen.getByDisplayValue('Sharpe'), { target: { value: '' } });
    fireEvent.change(screen.getByPlaceholderText('新分组匹配值'), { target: { value: 'alpha' } });
    fireEvent.click(screen.getByRole('button', { name: '添加分组' }));
    fireEvent.click(screen.getByRole('button', { name: '保存指标设置' }));

    await waitFor(() => {
      expect(api.updateWorkspaceConfig).not.toHaveBeenCalled();
      expect(
        screen.getByText(/请填写指标文件路径，或先清空字段、匹配键与分组后再保存清空配置/)
      ).toBeInTheDocument();
    });
  });

  it('clears metric_display to null and resets local form when all fields/match_key/profiles are empty', async () => {
    render(<SettingsModal />);
    fireEvent.click(screen.getByRole('button', { name: '展示指标' }));
    fireEvent.change(screen.getByDisplayValue('artifacts/metrics.yaml'), {
      target: { value: '   ' },
    });
    const profileInput = screen.getByPlaceholderText('新分组匹配值');
    fireEvent.change(profileInput, { target: { value: 'draft_group' } });
    // 清空默认字段（将 key 与 label 都置空）
    fireEvent.change(screen.getByDisplayValue('sharpe'), { target: { value: '' } });
    fireEvent.change(screen.getByDisplayValue('Sharpe'), { target: { value: '' } });
    fireEvent.click(screen.getByRole('button', { name: '保存指标设置' }));

    await waitFor(() => {
      expect(api.updateWorkspaceConfig).toHaveBeenCalledWith({ metric_display: null });
      expect(screen.getByText('展示指标配置已清空')).toBeInTheDocument();
      expect(profileInput).toHaveValue('');
    });
  });

  it('forwards partially filled metric row (key without label) to backend validation instead of dropping it', async () => {
    render(<SettingsModal />);
    fireEvent.click(screen.getByRole('button', { name: '展示指标' }));
    fireEvent.click(screen.getByRole('button', { name: '添加指标' }));

    const keyInputs = screen.getAllByPlaceholderText('键名 / dot.path');
    fireEvent.change(keyInputs[keyInputs.length - 1], { target: { value: 'orphan_key' } });
    fireEvent.click(screen.getByRole('button', { name: '保存指标设置' }));

    await waitFor(() => {
      expect(api.updateWorkspaceConfig).toHaveBeenCalledWith({
        metric_display: {
          source_file: 'artifacts/metrics.yaml',
          fields: [
            { key: 'sharpe', label: 'Sharpe' },
            { key: 'orphan_key', label: '' },
          ],
        },
      });
    });
  });

  it('strips legacy extra properties like format when saving metric fields', async () => {
    useWorkspaceStore.setState({
      overview: {
        active: true,
        workspace_path: '/ws/legacy',
        recent_workspaces: [],
        workspace: {
          workspace_name: 'LegacyWS',
          active_version: null,
          active_branch: 'main',
          next_version_id: 1,
          metric_display: {
            source_file: 'artifacts/metrics.yaml',
            fields: [{ key: 'sharpe', label: 'Sharpe', format: 'percent' } as any],
          },
          branches: { main: '' },
          tags: {},
          versions: {},
        },
        dag: null,
      },
    });
    render(<SettingsModal />);
    fireEvent.click(screen.getByRole('button', { name: '展示指标' }));
    fireEvent.click(screen.getByRole('button', { name: '保存指标设置' }));

    await waitFor(() => {
      expect(api.updateWorkspaceConfig).toHaveBeenCalledWith({
        metric_display: {
          source_file: 'artifacts/metrics.yaml',
          fields: [{ key: 'sharpe', label: 'Sharpe' }],
        },
      });
    });
  });

  it('forwards partially filled metric row (label without key) to backend validation instead of dropping it', async () => {
    render(<SettingsModal />);
    fireEvent.click(screen.getByRole('button', { name: '展示指标' }));
    fireEvent.click(screen.getByRole('button', { name: '添加指标' }));

    const labelInputs = screen.getAllByPlaceholderText('标签');
    fireEvent.change(labelInputs[labelInputs.length - 1], { target: { value: 'OrphanLabel' } });
    fireEvent.click(screen.getByRole('button', { name: '保存指标设置' }));

    await waitFor(() => {
      expect(api.updateWorkspaceConfig).toHaveBeenCalledWith({
        metric_display: {
          source_file: 'artifacts/metrics.yaml',
          fields: [
            { key: 'sharpe', label: 'Sharpe' },
            { key: '', label: 'OrphanLabel' },
          ],
        },
      });
    });
  });

  it('saves metrics configuration in metrics tab', async () => {
    render(<SettingsModal />);
    fireEvent.click(screen.getByRole('button', { name: '展示指标' }));

    const saveMetricsBtn = screen.getByRole('button', { name: '保存指标设置' });
    fireEvent.click(saveMetricsBtn);

    await waitFor(() => {
      expect(api.updateWorkspaceConfig).toHaveBeenCalled();
      expect(screen.getByText('展示指标配置已保存')).toBeInTheDocument();
    });
  });

  it('switches theme directly in global tab without a save button', async () => {
    render(<SettingsModal />);
    fireEvent.click(screen.getByRole('button', { name: '偏好设置' }));
    expect(screen.queryByRole('button', { name: '保存偏好设置' })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '浅色' }));
    expect(document.documentElement.classList.contains('dark')).toBe(false);
    fireEvent.click(screen.getByRole('button', { name: '深色' }));
    expect(document.documentElement.classList.contains('dark')).toBe(true);
  });

  it('clears all locks with custom internal confirm modal in Danger Zone', async () => {
    render(<SettingsModal />);
    fireEvent.click(screen.getByRole('button', { name: '危险区' }));

    const clearLocksBtn = screen.getByRole('button', { name: '清除全库锁定' });
    fireEvent.click(clearLocksBtn);

    // 验证内部高品质暗黑确认弹窗弹出
    expect(screen.getByText('一键清除全库锁定')).toBeInTheDocument();
    expect(screen.getByText(/确定批量清除工作区内所有版本的 .lock/)).toBeInTheDocument();

    // 点击弹窗内的确认按钮
    const confirmBtn = screen.getByRole('button', { name: '确认清除全部锁定' });
    fireEvent.click(confirmBtn);

    await waitFor(() => {
      expect(api.clearAllLocks).toHaveBeenCalled();
      expect(screen.getByText(/已清除全库 3 个版本的锁定文件/)).toBeInTheDocument();
    });
  });

  it('handles WorkspaceTab recent list actions and workspace name update', async () => {
    const openWorkspaceSpy = vi.fn().mockResolvedValue({
      workspace: { workspace_name: 'Other_WS' },
    });
    const loadOverviewSpy = vi.fn().mockResolvedValue(undefined);
    (api.removeRecentWorkspace as any).mockResolvedValue(['D:/Quant_Strategies']);
    useWorkspaceStore.setState({
      openWorkspace: openWorkspaceSpy,
      loadOverview: loadOverviewSpy,
      overview: {
        active: true,
        workspace_path: 'D:/Quant_Strategies',
        workspace: {
          workspace_name: 'CTA_Portfolio',
          active_version: 'v1_base',
          active_branch: 'main',
          next_version_id: 2,
          branches: { main: 'v1_base' },
          tags: {},
          versions: {},
        },
        dag: null,
        recent_workspaces: ['D:/Quant_Strategies', 'D:/Other_WS'],
      },
    });

    render(<SettingsModal />);

    // 历史工作区直接来自 overview.recent_workspaces
    await waitFor(() => {
      expect(screen.getByRole('button', { name: '清理失效路径' })).toBeInTheDocument();
    });

    // 从历史工作区打开非当前项
    const openButtons = screen.getAllByRole('button', { name: '打开' });
    fireEvent.click(openButtons[openButtons.length - 1]);
    await waitFor(() => {
      expect(openWorkspaceSpy).toHaveBeenCalledWith('D:/Other_WS');
    });

    // 历史工作区清理失效路径（此时 mocked removeRecentWorkspace 返回 ['D:/Quant_Strategies']）
    fireEvent.click(screen.getByRole('button', { name: '清理失效路径' }));
    await waitFor(() => {
      expect(api.removeRecentWorkspace).toHaveBeenCalledWith(undefined, true);
      expect(screen.getByText('已清理所有物理失效路径')).toBeInTheDocument();
    });

    // 移除历史记录
    const removeBtns = screen.getAllByTitle('从历史记录移除');
    fireEvent.click(removeBtns[0]);
    await waitFor(() => {
      expect(api.removeRecentWorkspace).toHaveBeenCalledWith('D:/Quant_Strategies');
    });

    // 修改工作区名称
    fireEvent.change(screen.getByPlaceholderText('工作区名称'), {
      target: { value: 'CTA_Renamed' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存工作区设置' }));
    await waitFor(() => {
      expect(api.updateWorkspaceConfig).toHaveBeenCalledWith(
        expect.objectContaining({ workspace_name: 'CTA_Renamed' })
      );
    });
  });

  it('renders inactive workspace placeholder when no workspace is open', () => {
    useWorkspaceStore.setState({
      isSettingsModalOpen: true,
      overview: {
        active: false,
        workspace_path: null,
        workspace: null,
        dag: null,
        recent_workspaces: [],
      },
    });
    render(<SettingsModal />);
    expect(screen.getByText('当前未打开工作区')).toBeInTheDocument();
    expect(screen.getByText('暂无历史工作区记录')).toBeInTheDocument();
  });
});
