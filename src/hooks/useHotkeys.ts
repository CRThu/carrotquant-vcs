import { useEffect } from 'react';
import { useWorkspaceStore } from '../store/workspaceStore';

export function useHotkeys() {
  const {
    isDiffOpen,
    isEvolveModalOpen,
    isTrashModalOpen,
    isSettingsModalOpen,
    isDeleteModalOpen,
    isDeleting,
    closeDiff,
    setEvolveModalOpen,
    setTrashModalOpen,
    setSettingsModalOpen,
    closeDeleteModal,
    selectVersion,
  } = useWorkspaceStore();

  useEffect(() => {
    const anyModalOpen =
      isDiffOpen ||
      isEvolveModalOpen ||
      isTrashModalOpen ||
      isSettingsModalOpen ||
      isDeleteModalOpen;

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return;

      // 1. Ctrl + F 聚焦搜索框（在弹窗、Diff 视窗、本地遮罩或 Monaco 编辑器内不劫持）
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
        const target = e.target;
        const hasOverlay = Boolean(document.querySelector('.fixed.inset-0'));
        if (anyModalOpen || hasOverlay || (target instanceof Element && target.closest('.monaco-editor'))) {
          return;
        }
        e.preventDefault();
        const searchInput = document.getElementById('search-strategy-input');
        if (searchInput) {
          searchInput.focus();
        }
      }

      // 2. Escape 按 App.tsx 挂载叠放顺序由顶到底关闭；删除在途时拦截误关
      if (e.key === 'Escape') {
        if (isSettingsModalOpen) {
          setSettingsModalOpen(false);
        } else if (isDeleteModalOpen) {
          if (!isDeleting) closeDeleteModal();
        } else if (isTrashModalOpen) {
          setTrashModalOpen(false);
        } else if (isEvolveModalOpen) {
          setEvolveModalOpen(false);
        } else if (isDiffOpen) {
          closeDiff();
        } else {
          const tag = (e.target as HTMLElement | null)?.tagName;
          if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') {
            return;
          }
          selectVersion(null);
        }
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [
    isDiffOpen,
    isEvolveModalOpen,
    isTrashModalOpen,
    isSettingsModalOpen,
    isDeleteModalOpen,
    isDeleting,
    closeDiff,
    setEvolveModalOpen,
    setTrashModalOpen,
    setSettingsModalOpen,
    closeDeleteModal,
    selectVersion,
  ]);
}
