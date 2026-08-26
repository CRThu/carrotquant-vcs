import { describe, it, expect } from 'vitest';
import { useWorkspaceStore } from '../store/workspaceStore';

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
});
