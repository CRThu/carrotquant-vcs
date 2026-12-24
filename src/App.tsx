import React, { useEffect } from 'react';
import { AlertCircle, X } from 'lucide-react';
import { useWorkspaceStore } from './store/workspaceStore';
import { useHotkeys } from './hooks/useHotkeys';
import { Header } from './components/Header';
import { EmptyState } from './components/EmptyState';
import { DagCanvas } from './features/dag/DagCanvas';
import { VersionDetailSidebar } from './components/VersionDetailSidebar';
import { DiffWindow } from './features/diff/DiffWindow';
import { EvolveModal } from './features/modals/EvolveModal';
import { TrashModal } from './features/modals/TrashModal';
import { DeleteConfirmModal } from './features/modals/DeleteConfirmModal';
import { SettingsModal } from './features/settings/SettingsModal';

export const App: React.FC = () => {
  const { overview, loadOverview, isLoading, error, clearError } = useWorkspaceStore();
  useHotkeys();

  useEffect(() => {
    loadOverview();
  }, [loadOverview]);

  return (
    <div className="h-screen w-screen flex flex-col bg-canvas text-ink overflow-hidden font-sans select-none">
      {/* 顶栏 */}
      <Header />

      {/* 全局非阻断错误提示栏 */}
      {error && (
        <div
          role="alert"
          className="px-4 py-2 bg-danger-soft border-b border-danger-border text-danger-fg text-xs flex items-center justify-between gap-3 shrink-0"
        >
          <div className="flex items-center gap-2 min-w-0">
            <AlertCircle className="w-4 h-4 shrink-0" />
            <span className="truncate">{error}</span>
          </div>
          <button
            type="button"
            onClick={clearError}
            className="p-0.5 hover:bg-black/10 dark:hover:bg-white/10 rounded transition-colors shrink-0"
            title="关闭提示"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}

      {/* 主工作区 */}
      <main className="flex-1 flex overflow-hidden relative">
        {overview?.active ? (
          <>
            <DagCanvas />
            <VersionDetailSidebar />
          </>
        ) : isLoading ? (
          <div className="flex-1 flex items-center justify-center text-ink-muted text-xs font-mono">
            正在加载工作区...
          </div>
        ) : (
          <EmptyState />
        )}
      </main>

      {/* 全局弹窗视窗 */}
      <DiffWindow />
      <EvolveModal />
      <TrashModal />
      <DeleteConfirmModal />
      <SettingsModal />
    </div>
  );
};
export default App;
