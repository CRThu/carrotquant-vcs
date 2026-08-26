import { useEffect } from 'react';
import { useWorkspaceStore } from '../store/workspaceStore';

export function useHotkeys() {
  const {
    isDiffOpen,
    isEvolveModalOpen,
    isMergeModalOpen,
    isTrashModalOpen,
    isSettingsModalOpen,
    isDeleteModalOpen,
    closeDiff,
    setEvolveModalOpen,
    setMergeModalOpen,
    setTrashModalOpen,
    setSettingsModalOpen,
    closeDeleteModal,
    selectVersion,
  } = useWorkspaceStore();

  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      // 1. Ctrl + F 聚焦搜索框
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
        e.preventDefault();
        const searchInput = document.getElementById('search-strategy-input');
        if (searchInput) {
          searchInput.focus();
        }
      }

      // 2. Escape 关闭当前打开的弹窗或取消选择
      if (e.key === 'Escape') {
        if (isDiffOpen) {
          closeDiff();
        } else if (isEvolveModalOpen) {
          setEvolveModalOpen(false);
        } else if (isMergeModalOpen) {
          setMergeModalOpen(false);
        } else if (isTrashModalOpen) {
          setTrashModalOpen(false);
        } else if (isSettingsModalOpen) {
          setSettingsModalOpen(false);
        } else if (isDeleteModalOpen) {
          closeDeleteModal();
        } else {
          selectVersion(null);
        }
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [
    isDiffOpen,
    isEvolveModalOpen,
    isMergeModalOpen,
    isTrashModalOpen,
    isSettingsModalOpen,
    isDeleteModalOpen,
  ]);
}
