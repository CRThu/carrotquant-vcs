import { describe, it, expect, vi } from 'vitest';
import { useWorkspaceStore } from '../store/workspaceStore';

vi.mock('../api/client', () => ({
  openWorkspace: vi.fn().mockRejectedValue(new Error('路径不存在或无效')),
  closeWorkspace: vi.fn().mockResolvedValue({
    active: false,
    workspace_path: null,
    workspace: null,
    dag: null,
    recent_workspaces: ['D:/Old'],
  }),
  extractErrorMessage: vi.fn((err: any) => err?.message || 'Error'),
}));

describe('Workspace Zustand Store', () => {
  it('should update search query correctly', () => {
    useWorkspaceStore.getState().setSearchQuery('rsi');
    expect(useWorkspaceStore.getState().searchQuery).toBe('rsi');

    useWorkspaceStore.getState().setSearchQuery('');
    expect(useWorkspaceStore.getState().searchQuery).toBe('');
  });

  it('should toggle modal states', () => {
    useWorkspaceStore.getState().setEvolveModalOpen(true);
    expect(useWorkspaceStore.getState().isEvolveModalOpen).toBe(true);

    useWorkspaceStore.getState().setEvolveModalOpen(false);
    expect(useWorkspaceStore.getState().isEvolveModalOpen).toBe(false);

    useWorkspaceStore.getState().openDeleteModal('v1_test');
    expect(useWorkspaceStore.getState().isDeleteModalOpen).toBe(true);
    expect(useWorkspaceStore.getState().versionToDelete).toBe('v1_test');

    useWorkspaceStore.getState().closeDeleteModal();
    expect(useWorkspaceStore.getState().isDeleteModalOpen).toBe(false);
    expect(useWorkspaceStore.getState().versionToDelete).toBe(null);
  });

  it('should switch diff modes', () => {
    useWorkspaceStore.getState().setDiffMode('table');
    expect(useWorkspaceStore.getState().diffMode).toBe('table');

    useWorkspaceStore.getState().setDiffMode('image');
    expect(useWorkspaceStore.getState().diffMode).toBe('image');

    useWorkspaceStore.getState().setDiffMode('source');
    expect(useWorkspaceStore.getState().diffMode).toBe('source');
  });

  it('should handle openWorkspace and propagate error', async () => {
    await expect(useWorkspaceStore.getState().openWorkspace('non_existent_invalid_path_12345')).rejects.toThrow('路径不存在或无效');
    expect(useWorkspaceStore.getState().isLoading).toBe(false);
    expect(useWorkspaceStore.getState().error).toBe('路径不存在或无效');
  });

  it('should handle closeWorkspace and reset workspace state', async () => {
    useWorkspaceStore.setState({ selectedVersionId: 'v1', isDiffOpen: true });
    await useWorkspaceStore.getState().closeWorkspace();
    expect(useWorkspaceStore.getState().overview?.active).toBe(false);
    expect(useWorkspaceStore.getState().selectedVersionId).toBe(null);
    expect(useWorkspaceStore.getState().isDiffOpen).toBe(false);
  });
});

