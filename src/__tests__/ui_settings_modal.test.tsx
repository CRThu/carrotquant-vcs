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
    default_workspace: null,
    editor_command: 'code',
    server_port: 28888,
    theme: 'dark',
  }),
  updateGlobalConfig: vi.fn().mockResolvedValue({}),
  listBackups: vi.fn().mockResolvedValue([
    { filename: '20260827_backup.zip', created_at: '2026-08-27 10:00:00', size_bytes: 1024, note: 'Daily backup' },
  ]),
  createBackup: vi.fn().mockResolvedValue({}),
  restoreBackup: vi.fn().mockResolvedValue({}),
  clearAllLocks: vi.fn().mockResolvedValue(3),
  extractErrorMessage: vi.fn((err: any) => err?.message || 'Error'),
}));

describe('UI: SettingsModal Component (Tabs & Actions)', () => {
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

  it('switches tabs between Workspace, Global, Backups, and Locks', async () => {
    render(<SettingsModal />);

    expect(screen.getByText('设置中心')).toBeInTheDocument();
    expect(screen.getByText('工作区路径')).toBeInTheDocument();

    // Switch to 偏好设置
    fireEvent.click(screen.getByRole('button', { name: '偏好设置' }));
    expect(screen.getByText('外部编辑器指令')).toBeInTheDocument();

    // Switch to 快照归档
    fireEvent.click(screen.getByRole('button', { name: '快照归档' }));
    await waitFor(() => {
      expect(screen.getByText('20260827_backup.zip')).toBeInTheDocument();
    });

    // Switch to 版本锁定
    fireEvent.click(screen.getByRole('button', { name: '版本锁定' }));
    expect(screen.getAllByText('版本锁定').length).toBeGreaterThanOrEqual(1);
  });

  it('triggers workspace switch and displays feedback message', async () => {
    const openWorkspaceSpy = vi.fn().mockResolvedValue({
      workspace: { workspace_name: 'New_CTA_Portfolio' },
    });
    useWorkspaceStore.setState({ openWorkspace: openWorkspaceSpy });

    render(<SettingsModal />);
    const switchBtn = screen.getByRole('button', { name: '切换' });
    fireEvent.click(switchBtn);

    await waitFor(() => {
      expect(openWorkspaceSpy).toHaveBeenCalledWith('D:/Quant_Strategies');
      expect(screen.getByText(/已成功切换工作区/)).toBeInTheDocument();
    });
  });

  it('saves workspace configuration changes', async () => {
    render(<SettingsModal />);

    const saveBtn = screen.getByRole('button', { name: '保存工作区设置' });
    fireEvent.click(saveBtn);

    await waitFor(() => {
      expect(api.updateWorkspaceConfig).toHaveBeenCalled();
      expect(screen.getByText('工作区设置已保存')).toBeInTheDocument();
    });
  });

  it('saves global configuration changes', async () => {
    render(<SettingsModal />);

    // Switch to 偏好设置
    fireEvent.click(screen.getByRole('button', { name: '偏好设置' }));

    const saveGlobalBtn = screen.getByRole('button', { name: '保存偏好设置' });
    fireEvent.click(saveGlobalBtn);

    await waitFor(() => {
      expect(api.updateGlobalConfig).toHaveBeenCalled();
      expect(screen.getByText('全局偏好已保存')).toBeInTheDocument();
    });
  });

  it('clears all locks when confirmed in Locks tab', async () => {
    vi.spyOn(window, 'confirm').mockReturnValue(true);

    render(<SettingsModal />);
    fireEvent.click(screen.getByRole('button', { name: '版本锁定' }));

    const clearLocksBtn = screen.getByRole('button', { name: /一键清除全部锁定/ });
    fireEvent.click(clearLocksBtn);

    await waitFor(() => {
      expect(api.clearAllLocks).toHaveBeenCalled();
      expect(screen.getByText(/已清除全库 3 个版本的锁定文件/)).toBeInTheDocument();
    });
  });
});
