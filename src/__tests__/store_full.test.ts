import { describe, it, expect, vi, beforeEach } from 'vitest';
import { useWorkspaceStore } from '../store/workspaceStore';
import * as api from '../api/client';

vi.mock('../api/client');

describe('Store Full Coverage Test Suite', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    useWorkspaceStore.setState({
      overview: null,
      isLoading: false,
      error: null,
      searchQuery: '',
      selectedVersionId: null,
      selectedVersion: null,
      isDiffOpen: false,
      diffBaseId: null,
      diffTargetId: null,
      diffMode: 'source',
      diffData: null,
      selectedDiffFile: null,
      isDiffLoading: false,
      isEvolveModalOpen: false,
      isTrashModalOpen: false,
      isSettingsModalOpen: false,
      isDeleteModalOpen: false,
      versionToDelete: null,
    });
  });

  it('handles loadOverview success and auto-selects active version', async () => {
    (api.getWorkspaceOverview as any).mockResolvedValueOnce({
      active: true,
      workspace: {
        workspace_name: 'TestWS',
        active_version: 'v1',
        branches: { main: 'v1' },
      },
    });
    (api.getVersion as any).mockResolvedValueOnce({ id: 'v1', meta: { title: 'V1' } });

    await useWorkspaceStore.getState().loadOverview();
    expect(useWorkspaceStore.getState().overview?.active).toBe(true);
    expect(useWorkspaceStore.getState().selectedVersionId).toBe('v1');
  });

  it('handles loadOverview failure', async () => {
    (api.getWorkspaceOverview as any).mockRejectedValueOnce(new Error('Network Fail'));
    (api.extractErrorMessage as any).mockReturnValueOnce('Network Fail');

    await useWorkspaceStore.getState().loadOverview();
    expect(useWorkspaceStore.getState().error).toBe('Network Fail');
    expect(useWorkspaceStore.getState().isLoading).toBe(false);
  });

  it('handles openWorkspace, closeWorkspace, and reindex', async () => {
    (api.openWorkspace as any).mockResolvedValueOnce({
      active: true,
      workspace: { branches: { main: 'v1' } },
    });
    const ws = await useWorkspaceStore.getState().openWorkspace('D:/WS');
    expect(ws?.active).toBe(true);

    // closeWorkspace
    (api.closeWorkspace as any).mockResolvedValueOnce({ active: false });
    await useWorkspaceStore.getState().closeWorkspace();
    expect(useWorkspaceStore.getState().overview?.active).toBe(false);

    // reindex
    (api.reindexWorkspace as any).mockResolvedValueOnce({});
    (api.getWorkspaceOverview as any).mockResolvedValueOnce({ active: true });
    await useWorkspaceStore.getState().reindex();
    expect(api.reindexWorkspace).toHaveBeenCalled();
  });

  it('handles removeRecentWorkspace and search query', async () => {
    useWorkspaceStore.setState({
      overview: { active: true, recent_workspaces: ['D:/WS1', 'D:/WS2'] } as any,
    });
    (api.removeRecentWorkspace as any).mockResolvedValueOnce(['D:/WS1']);

    await useWorkspaceStore.getState().removeRecentWorkspace('D:/WS2');
    expect(useWorkspaceStore.getState().overview?.recent_workspaces).toEqual(['D:/WS1']);

    useWorkspaceStore.getState().setSearchQuery('rsi');
    expect(useWorkspaceStore.getState().searchQuery).toBe('rsi');
  });

  it('handles selectVersion with null and error handling', async () => {
    await useWorkspaceStore.getState().selectVersion(null);
    expect(useWorkspaceStore.getState().selectedVersionId).toBeNull();

    (api.getVersion as any).mockRejectedValueOnce(new Error('Fail'));
    (api.extractErrorMessage as any).mockReturnValueOnce('Fail');
    await useWorkspaceStore.getState().selectVersion('v1');
    // 拉取失败须回滚选中态并上报 error，避免“高亮 A、详情显示 B”
    expect(useWorkspaceStore.getState().selectedVersionId).toBeNull();
    expect(useWorkspaceStore.getState().selectedVersion).toBeNull();
    expect(useWorkspaceStore.getState().error).toBe('Fail');
  });

  it('guards delete modal close while deleting and bumps sessionEpoch on workspace switch', async () => {
    useWorkspaceStore.setState({
      isDeleteModalOpen: true,
      versionToDelete: 'v1',
      isDeleting: true,
      isSettingsModalOpen: true,
      searchQuery: 'stale',
    });
    useWorkspaceStore.getState().closeDeleteModal();
    expect(useWorkspaceStore.getState().isDeleteModalOpen).toBe(true);

    const prevEpoch = useWorkspaceStore.getState().sessionEpoch;
    (api.openWorkspace as any).mockResolvedValueOnce({ active: true, workspace: null, dag: null });
    await useWorkspaceStore.getState().openWorkspace('D:/NextWS');
    const next = useWorkspaceStore.getState();
    expect(next.sessionEpoch).toBe(prevEpoch + 1);
    expect(next.isDeleteModalOpen).toBe(false);
    expect(next.isSettingsModalOpen).toBe(false);
    expect(next.isDeleting).toBe(false);
    expect(next.searchQuery).toBe('');
  });

  it('handles activateVersion and toggleLock', async () => {
    (api.activateVersion as any).mockResolvedValueOnce({});
    (api.getWorkspaceOverview as any).mockResolvedValue({ active: true });
    (api.getVersion as any).mockResolvedValue({ id: 'v1', is_locked: false });

    await useWorkspaceStore.getState().activateVersion('v1');
    expect(api.activateVersion).toHaveBeenCalledWith('v1');

    // toggleLock (Lock)
    useWorkspaceStore.setState({ selectedVersion: { id: 'v1', is_locked: false } as any });
    (api.lockVersion as any).mockResolvedValueOnce({});
    await useWorkspaceStore.getState().toggleLock('v1');
    expect(api.lockVersion).toHaveBeenCalledWith('v1');

    // toggleLock (Unlock)
    useWorkspaceStore.setState({ selectedVersion: { id: 'v1', is_locked: true } as any });
    (api.unlockVersion as any).mockResolvedValueOnce({});
    await useWorkspaceStore.getState().toggleLock('v1');
    expect(api.unlockVersion).toHaveBeenCalledWith('v1');
  });

  it('handles diff lifecycle: openDiff, selectDiffFile, setDiffMode, closeDiff', async () => {
    (api.getDiff as any)
      .mockResolvedValueOnce({
        base_version: 'v1',
        target_version: 'v2',
        changed_files: [{ path: 'src/strategy.py', status: 'modified' }],
      })
      .mockResolvedValueOnce({
        base_version: 'v1',
        target_version: 'v2',
        changed_files: [{ path: 'src/strategy.py', status: 'modified' }],
        file_diff: {
          path: 'src/strategy.py',
          base_content: 'a',
          target_content: 'b',
          language: 'python',
          is_binary: false,
        },
      });

    await useWorkspaceStore.getState().openDiff('v1', 'v2');
    expect(useWorkspaceStore.getState().isDiffOpen).toBe(true);
    expect(useWorkspaceStore.getState().selectedDiffFile).toBe('src/strategy.py');
    expect(useWorkspaceStore.getState().diffData?.file_diff?.path).toBe('src/strategy.py');

    // selectDiffFile 成功后更新 file_diff
    (api.getDiff as any).mockResolvedValueOnce({
      base_version: 'v1',
      target_version: 'v2',
      changed_files: [{ path: 'config/config.yaml', status: 'modified' }],
      file_diff: {
        path: 'config/config.yaml',
        base_content: 'x: 1',
        target_content: 'x: 2',
        language: 'yaml',
        is_binary: false,
      },
    });
    await useWorkspaceStore.getState().selectDiffFile('config/config.yaml');
    expect(useWorkspaceStore.getState().selectedDiffFile).toBe('config/config.yaml');
    expect(useWorkspaceStore.getState().diffData?.file_diff?.path).toBe('config/config.yaml');

    // selectDiffFile 失败时清空旧 file_diff，避免在新文件名下串显示旧内容
    (api.getDiff as any).mockRejectedValueOnce(new Error('read failed'));
    (api.extractErrorMessage as any).mockReturnValueOnce('read failed');
    await useWorkspaceStore.getState().selectDiffFile('broken.py');
    expect(useWorkspaceStore.getState().selectedDiffFile).toBe('broken.py');
    expect(useWorkspaceStore.getState().diffData?.file_diff).toBeUndefined();

    useWorkspaceStore.getState().setDiffMode('table');
    expect(useWorkspaceStore.getState().diffMode).toBe('table');

    useWorkspaceStore.getState().closeDiff();
    expect(useWorkspaceStore.getState().isDiffOpen).toBe(false);
  });

  it('handles delete modal and confirmDelete', async () => {
    useWorkspaceStore.getState().openDeleteModal('v1');
    expect(useWorkspaceStore.getState().isDeleteModalOpen).toBe(true);
    expect(useWorkspaceStore.getState().versionToDelete).toBe('v1');

    (api.deleteVersion as any).mockResolvedValueOnce({});
    (api.getWorkspaceOverview as any).mockResolvedValue({ active: true });
    useWorkspaceStore.setState({ selectedVersionId: 'v1' });

    await useWorkspaceStore.getState().confirmDelete();
    expect(api.deleteVersion).toHaveBeenCalledWith('v1');
    expect(useWorkspaceStore.getState().isDeleteModalOpen).toBe(false);
    expect(useWorkspaceStore.getState().selectedVersionId).toBeNull();

    useWorkspaceStore.getState().closeDeleteModal();
    expect(useWorkspaceStore.getState().versionToDelete).toBeNull();
  });
});
