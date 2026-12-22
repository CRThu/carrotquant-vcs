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
  getGlobalConfig: vi.fn().mockResolvedValue({
    recent_workspaces: [],
    editor_command: 'code',
    server_port: 28888,
    theme: 'dark',
  }),
  updateGlobalConfig: vi.fn().mockResolvedValue({}),
  listBackups: vi.fn().mockResolvedValue([
    { filename: '20260827_backup.zip', created_at: '2026-08-27 10:00:00', size_bytes: 1024, note: 'Daily backup' },
  ]),
  removeRecentWorkspace: vi.fn().mockResolvedValue([]),
  createBackup: vi.fn().mockResolvedValue({}),
  restoreBackup: vi.fn().mockResolvedValue({}),
  clearAllLocks: vi.fn().mockResolvedValue(3),
  getWorkspaceOverview: vi.fn().mockResolvedValue({ active: true }),
  reindexWorkspace: vi.fn().mockResolvedValue({
    scanned_count: 5,
    fixed_nodes: 1,
    cleaned_broken_references: [],
  }),
  extractErrorMessage: vi.fn((err: any) => err?.message || 'Error'),
}));

describe('UI: SettingsModal Component (5 Tabs & Actions & In-Modal Confirm)', () => {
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
            fields: [{ key: 'sharpe', label: 'Sharpe', format: 'number' }],
          },
        },
        dag: null,
        recent_workspaces: [],
      },
    });
  });

  it('switches between all 5 tabs: Workspace, Metrics, Global, Backups, and Danger Zone', async () => {
    render(<SettingsModal />);

    expect(screen.getByText('设置中心')).toBeInTheDocument();
    expect(screen.getByText('打开/切换工作区')).toBeInTheDocument();

    // Switch to 展示指标
    fireEvent.click(screen.getByRole('button', { name: '展示指标' }));
    expect(screen.getByText('指标文件路径')).toBeInTheDocument();

    // Switch to 偏好设置
    fireEvent.click(screen.getByRole('button', { name: '偏好设置' }));
    expect(screen.getByText('外部编辑器命令')).toBeInTheDocument();

    // Switch to 快照归档
    fireEvent.click(screen.getByRole('button', { name: '快照归档' }));
    await waitFor(() => {
      expect(screen.getByText('20260827_backup.zip')).toBeInTheDocument();
    });

    // Switch to 危险区
    fireEvent.click(screen.getByRole('button', { name: '危险区' }));
    expect(screen.getByText('危险操作区 (Danger Zone)')).toBeInTheDocument();
    expect(screen.getByText('清除全库版本锁定')).toBeInTheDocument();
  });

  it('triggers workspace switch and displays feedback message', async () => {
    const openWorkspaceSpy = vi.fn().mockResolvedValue({
      workspace: { workspace_name: 'New_CTA_Portfolio' },
    });
    useWorkspaceStore.setState({ openWorkspace: openWorkspaceSpy });

    render(<SettingsModal />);
    const switchBtn = screen.getByRole('button', { name: '打开' });
    fireEvent.click(switchBtn);

    await waitFor(() => {
      expect(openWorkspaceSpy).toHaveBeenCalledWith('D:/Quant_Strategies');
      expect(screen.getByText(/已切换工作区/)).toBeInTheDocument();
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
              group_x: [{ key: 'stats.ratio', label: 'Ratio', format: 'number' }],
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
            fields: [{ key: 'score', label: 'Score', format: 'number' }],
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
    expect(screen.getByDisplayValue('artifacts/metrics.yaml')).toBeInTheDocument();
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

  it('saves global configuration changes in global tab', async () => {
    render(<SettingsModal />);
    fireEvent.click(screen.getByRole('button', { name: '偏好设置' }));

    const saveGlobalBtn = screen.getByRole('button', { name: '保存偏好设置' });
    fireEvent.click(saveGlobalBtn);

    await waitFor(() => {
      expect(api.updateGlobalConfig).toHaveBeenCalled();
      expect(screen.getByText('全局偏好设置已保存')).toBeInTheDocument();
    });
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

  it('creates and restores backup snapshot in backups tab', async () => {
    (api.createBackup as any).mockResolvedValueOnce({
      filename: 'backup_new.zip',
      created_at: '2026-08-28 16:00:00',
      size_bytes: 1024 * 1024,
      note: 'My Note',
    });
    (api.restoreBackup as any).mockResolvedValueOnce({});
    (api.getWorkspaceOverview as any).mockResolvedValue({ active: true });

    render(<SettingsModal />);
    fireEvent.click(screen.getByRole('button', { name: '快照归档' }));

    const noteInput = screen.getByPlaceholderText('备份备注');
    fireEvent.change(noteInput, { target: { value: 'My Note' } });

    const createBtn = screen.getByRole('button', { name: '生成快照' });
    fireEvent.click(createBtn);

    await waitFor(() => {
      expect(api.createBackup).toHaveBeenCalledWith('My Note');
    });

    // 触发还原
    const restoreBtns = screen.getAllByRole('button', { name: /还原/i });
    if (restoreBtns.length > 0) {
      fireEvent.click(restoreBtns[0]);
      // 确认弹窗
      const confirmRestoreBtn = screen.getByRole('button', { name: '确认还原快照' });
      fireEvent.click(confirmRestoreBtn);

      await waitFor(() => {
        expect(api.restoreBackup).toHaveBeenCalled();
      });
    }
  });
});
