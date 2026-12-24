import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { VersionDetailSidebar } from '../components/VersionDetailSidebar';
import { EvolveModal } from '../features/modals/EvolveModal';
import { TrashModal } from '../features/modals/TrashModal';
import { DeleteConfirmModal } from '../features/modals/DeleteConfirmModal';
import { useWorkspaceStore } from '../store/workspaceStore';
import * as api from '../api/client';

vi.mock('../api/client', () => ({
  getRandomVersionName: vi.fn().mockResolvedValue('swift_beacon'),
  createVersion: vi.fn().mockResolvedValue({ id: 'v2_new' }),
  mergeVersions: vi.fn().mockResolvedValue({ id: 'v3_merged' }),
  listTrash: vi.fn().mockResolvedValue([
    { version_id: 'v1_deleted', deleted_at: '2026-08-27 10:00:00' },
  ]),
  restoreTrash: vi.fn().mockResolvedValue({}),
  purgeTrash: vi.fn().mockResolvedValue({}),
  deleteVersion: vi.fn().mockResolvedValue({}),
  activateVersion: vi.fn().mockResolvedValue({}),
  lockVersion: vi.fn().mockResolvedValue({}),
  unlockVersion: vi.fn().mockResolvedValue({}),
  getVersionFiles: vi.fn().mockResolvedValue([
    { path: 'src/strategy.py', size: 256, is_binary: false },
  ]),
  getVersionFileContent: vi.fn().mockResolvedValue({
    path: 'src/strategy.py',
    content: 'def initialize(context): pass',
    mime_type: 'text/x-python',
  }),
  setTag: vi.fn().mockResolvedValue({}),
  deleteTag: vi.fn().mockResolvedValue({}),
  extractErrorMessage: vi.fn((err: any) => err?.message || 'Error'),
}));

describe('UI: VersionDetailSidebar & Operation Modals', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  describe('VersionDetailSidebar', () => {
    it('renders selected version details and tabs', async () => {
      useWorkspaceStore.setState({
        selectedVersionId: 'v1',
        selectedVersion: {
          id: 'v1',
          meta: {
            name: 'base_strategy',
            parents: [],
            branch: 'main',
            title: 'Base Strategy',
            created_at: '2026-08-27',
            summary: 'Initial baseline',
          },
          is_locked: false,
          is_active: true,
          tags: ['production'],
          metrics: { sharpe: 2.15 },
        },
        overview: {
          active: true,
          workspace_path: 'D:/Quant',
          workspace: {
            workspace_name: 'Quant',
            active_version: 'v1',
            active_branch: 'main',
            next_version_id: 2,
            branches: { main: 'v1' },
            tags: { production: 'v1' },
            versions: {},
          },
          dag: null,
          recent_workspaces: [],
        },
      });

      render(<VersionDetailSidebar />);
      expect(screen.getByText('Base Strategy')).toBeInTheDocument();
      expect(screen.getByText('v1')).toBeInTheDocument();
      expect(screen.getAllByText('base_strategy').length).toBeGreaterThanOrEqual(1);
      expect(screen.getByText('Active')).toBeInTheDocument();
      expect(screen.getByText('production')).toBeInTheDocument();

      // Automatically fetches physical files on mount
      await waitFor(() => {
        expect(api.getVersionFiles).toHaveBeenCalledWith('v1');
      });
    });

    it('clicking lock button triggers toggleLock', async () => {
      const toggleLockSpy = vi.fn();
      useWorkspaceStore.setState({
        selectedVersionId: 'v1',
        selectedVersion: {
          id: 'v1',
          meta: {
            name: 'base_strategy',
            parents: [],
            branch: 'main',
            title: 'Base Strategy',
            created_at: '2026-08-27',
            summary: '',
          },
          is_locked: false,
          is_active: true,
          tags: [],
        },
        toggleLock: toggleLockSpy,
      });

      render(<VersionDetailSidebar />);
      const lockBtn = screen.getByRole('button', { name: /锁定版本/i });
      fireEvent.click(lockBtn);

      expect(toggleLockSpy).toHaveBeenCalledWith('v1');
    });
  });

  describe('EvolveModal', () => {
    it('creates a new version on form submission', async () => {
      const loadOverviewSpy = vi.fn();
      const selectVersionSpy = vi.fn();
      const setEvolveModalOpenSpy = vi.fn();

      useWorkspaceStore.setState({
        isEvolveModalOpen: true,
        selectedVersionId: 'v1',
        overview: {
          active: true,
          workspace_path: 'D:/Quant',
          workspace: {
            workspace_name: 'Quant',
            active_version: 'v1',
            active_branch: 'main',
            next_version_id: 2,
            branches: { main: 'v1' },
            tags: {},
            versions: {
              v1: {
                name: 'base_strategy',
                parents: [],
                branch: 'main',
                title: 'Base Strategy',
                created_at: '2026-08-27',
                summary: '',
              },
            },
          },
          dag: null,
          recent_workspaces: [],
        },
        loadOverview: loadOverviewSpy,
        selectVersion: selectVersionSpy,
        setEvolveModalOpen: setEvolveModalOpenSpy,
      });

      render(<EvolveModal />);
      expect(screen.getByText('新建版本')).toBeInTheDocument();

      const nameInput = screen.getByPlaceholderText('策略名称');
      fireEvent.change(nameInput, { target: { value: 'rsi_filter' } });

      const titleInput = screen.getByPlaceholderText('策略标题');
      fireEvent.change(titleInput, { target: { value: 'RSI 过滤增强' } });

      const submitBtn = screen.getByRole('button', { name: /创建版本/i });
      fireEvent.click(submitBtn);

      await waitFor(() => {
        expect(api.createVersion).toHaveBeenCalledWith(
          expect.objectContaining({
            name: 'rsi_filter',
            title: 'RSI 过滤增强',
          })
        );
      });
    });

    it('auto-switches to new branch mode when deriving from a non-head historical version', async () => {
      useWorkspaceStore.setState({
        isEvolveModalOpen: true,
        selectedVersionId: 'v4', // v4 是历史旧节点，main 的 Head 是 v6
        overview: {
          active: true,
          workspace_path: 'D:/Quant',
          workspace: {
            workspace_name: 'Quant',
            active_version: 'v6',
            active_branch: 'main',
            next_version_id: 7,
            branches: { main: 'v6' },
            tags: {},
            versions: {
              v4: {
                name: 'old_combo',
                parents: [],
                branch: 'main',
                title: 'Old Combo',
                created_at: '2026-08-27',
                summary: '',
              },
              v6: {
                name: 'head_sma',
                parents: ['v4'],
                branch: 'main',
                title: 'Head SMA',
                created_at: '2026-08-27',
                summary: '',
              },
            },
          },
          dag: null,
          recent_workspaces: [],
        },
      });

      render(<EvolveModal />);
      // 验证自动切换为新建分支模式并渲染分支输入框
      expect(screen.getByPlaceholderText('新分支名称')).toBeInTheDocument();
    });
  });

  describe('TrashModal', () => {
    it('lists trash items, triggers restore, and purges via in-modal confirm', async () => {
      useWorkspaceStore.setState({
        isTrashModalOpen: true,
      });

      render(<TrashModal />);
      await waitFor(() => {
        expect(screen.getByText('v1_deleted')).toBeInTheDocument();
      });

      const restoreBtn = screen.getByRole('button', { name: /还原/i });
      fireEvent.click(restoreBtn);

      await waitFor(() => {
        expect(api.restoreTrash).toHaveBeenCalledWith('v1_deleted');
      });

      // 非阻塞内部确认清空弹窗
      const purgeBtn = screen.getByRole('button', { name: '清空回收站' });
      fireEvent.click(purgeBtn);
      const confirmPurgeBtn = screen.getByRole('button', { name: '确认清空' });
      fireEvent.click(confirmPurgeBtn);

      await waitFor(() => {
        expect(api.purgeTrash).toHaveBeenCalled();
      });
    });
  });

  describe('DeleteConfirmModal', () => {
    it('confirms version deletion and invokes deleteVersion API', async () => {
      const loadOverviewSpy = vi.fn();

      useWorkspaceStore.setState({
        isDeleteModalOpen: true,
        versionToDelete: 'v1_test_del',
        loadOverview: loadOverviewSpy,
        selectedVersionId: 'v1_test_del',
        overview: {
          active: true,
          workspace_path: 'D:/Quant',
          workspace: {
            workspace_name: 'Quant',
            active_version: null,
            active_branch: 'main',
            next_version_id: 2,
            branches: {},
            tags: {},
            versions: {
              v1_test_del: {
                parents: [],
                branch: 'main',
                title: 'Test Delete',
                created_at: '2026-08-27',
                summary: '',
              },
            },
          },
          dag: null,
          recent_workspaces: [],
        },
      });

      render(<DeleteConfirmModal />);
      expect(screen.getByText('删除版本')).toBeInTheDocument();
      expect(screen.getByText('v1_test_del')).toBeInTheDocument();

      const confirmBtn = screen.getByRole('button', { name: /确认删除/i });
      fireEvent.click(confirmBtn);

      await waitFor(() => {
        expect(api.deleteVersion).toHaveBeenCalledWith('v1_test_del');
        expect(useWorkspaceStore.getState().isDeleteModalOpen).toBe(false);
      });
    });

    it('shows downstream lineage bridging notice and deleteError banner', () => {
      useWorkspaceStore.setState({
        isDeleteModalOpen: true,
        versionToDelete: 'v2',
        deleteError: '版本已被锁定',
        overview: {
          active: true,
          workspace_path: 'D:/Quant',
          workspace: {
            workspace_name: 'Quant',
            active_version: 'v3',
            active_branch: 'main',
            next_version_id: 4,
            branches: { main: 'v3' },
            tags: {},
            versions: {
              v1: { name: 'root', parents: [], branch: 'main', title: 'R', created_at: '', summary: '' },
              v2: { name: 'mid', parents: ['v1'], branch: 'main', title: 'M', created_at: '', summary: '' },
              v3: { name: 'leaf', parents: ['v2'], branch: 'main', title: 'L', created_at: '', summary: '' },
            },
          },
          dag: null,
          recent_workspaces: [],
        },
      });

      render(<DeleteConfirmModal />);
      expect(screen.getByText('版本已被锁定')).toBeInTheDocument();
      expect(screen.getByText(/拓扑继承/)).toBeInTheDocument();
      expect(screen.getByText(/v3/)).toBeInTheDocument();
      expect(screen.getByText(/v1/)).toBeInTheDocument();
    });
  });
});
