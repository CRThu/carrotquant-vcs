import { describe, it, expect, beforeEach } from 'vitest';
import { renderHook } from '@testing-library/react';
import { useHotkeys } from '../hooks/useHotkeys';
import { useWorkspaceStore } from '../store/workspaceStore';

describe('useHotkeys Hook Suite', () => {
  beforeEach(() => {
    useWorkspaceStore.setState({
      isDiffOpen: false,
      isEvolveModalOpen: false,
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

  it('closes trash, settings, and delete modals on Escape in priority order', () => {
    useWorkspaceStore.setState({ isTrashModalOpen: true });
    const { rerender } = renderHook(() => useHotkeys());
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    expect(useWorkspaceStore.getState().isTrashModalOpen).toBe(false);

    useWorkspaceStore.setState({ isSettingsModalOpen: true });
    rerender();
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    expect(useWorkspaceStore.getState().isSettingsModalOpen).toBe(false);

    useWorkspaceStore.setState({ isDeleteModalOpen: true });
    rerender();
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    expect(useWorkspaceStore.getState().isDeleteModalOpen).toBe(false);
  });

  it('focuses search input on Ctrl+F unless inside diff window or Monaco editor', () => {
    const input = document.createElement('input');
    input.id = 'search-strategy-input';
    document.body.appendChild(input);

    const { rerender } = renderHook(() => useHotkeys());
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'f', ctrlKey: true, cancelable: true }));
    expect(document.activeElement).toBe(input);

    input.blur();
    const monaco = document.createElement('div');
    monaco.className = 'monaco-editor';
    document.body.appendChild(monaco);
    monaco.dispatchEvent(new KeyboardEvent('keydown', { key: 'f', ctrlKey: true, bubbles: true, cancelable: true }));
    expect(document.activeElement).not.toBe(input);

    useWorkspaceStore.setState({ isDiffOpen: true });
    rerender();
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'f', ctrlKey: true, cancelable: true }));
    expect(document.activeElement).not.toBe(input);

    document.body.removeChild(input);
    document.body.removeChild(monaco);
  });
});
