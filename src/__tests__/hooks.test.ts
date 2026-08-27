import { describe, it, expect, beforeEach } from 'vitest';
import { renderHook } from '@testing-library/react';
import { useHotkeys } from '../hooks/useHotkeys';
import { useWorkspaceStore } from '../store/workspaceStore';

describe('useHotkeys Hook Suite', () => {
  beforeEach(() => {
    useWorkspaceStore.setState({
      isDiffOpen: false,
      isEvolveModalOpen: false,
      isMergeModalOpen: false,
      isTrashModalOpen: false,
      isSettingsModalOpen: false,
      isDeleteModalOpen: false,
      selectedVersionId: 'v1_test',
    });
  });

  it('closes diff window on Escape keydown', () => {
    useWorkspaceStore.setState({ isDiffOpen: true });
    renderHook(() => useHotkeys());

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    expect(useWorkspaceStore.getState().isDiffOpen).toBe(false);
  });

  it('closes evolve modal on Escape keydown', () => {
    useWorkspaceStore.setState({ isEvolveModalOpen: true });
    renderHook(() => useHotkeys());

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    expect(useWorkspaceStore.getState().isEvolveModalOpen).toBe(false);
  });

  it('clears selected version on Escape keydown when no modal is open', () => {
    useWorkspaceStore.setState({ selectedVersionId: 'v1_test' });
    renderHook(() => useHotkeys());

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    expect(useWorkspaceStore.getState().selectedVersionId).toBeNull();
  });
});
