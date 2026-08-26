import React, { useEffect } from 'react';
import { useWorkspaceStore } from './store/workspaceStore';
import { useHotkeys } from './hooks/useHotkeys';
import { Header } from './components/Header';
import { EmptyState } from './components/EmptyState';
import { DagCanvas } from './features/dag/DagCanvas';
import { VersionDetailSidebar } from './components/VersionDetailSidebar';
import { DiffWindow } from './features/diff/DiffWindow';
import { EvolveModal } from './features/modals/EvolveModal';
import { MergeModal } from './features/modals/MergeModal';
import { TrashModal } from './features/modals/TrashModal';
import { DeleteConfirmModal } from './features/modals/DeleteConfirmModal';
import { SettingsModal } from './features/settings/SettingsModal';

export const App: React.FC = () => {
  const { overview, loadOverview, isLoading } = useWorkspaceStore();
  useHotkeys();

  useEffect(() => {
    loadOverview();
  }, [loadOverview]);

  return (
    <div className="h-screen w-screen flex flex-col bg-[#0b0f19] text-slate-200 overflow-hidden font-sans select-none">
      {/* 顶栏 */}
      <Header />

      {/* 主工作区 */}
      <main className="flex-1 flex overflow-hidden relative">
        {overview?.active ? (
          <>
            <DagCanvas />
            <VersionDetailSidebar />
          </>
        ) : isLoading ? (
          <div className="flex-1 flex items-center justify-center text-slate-500 text-xs font-mono">
            正在加载量化工作区...
          </div>
        ) : (
          <EmptyState />
        )}
      </main>

      {/* 全局弹窗视窗 */}
      <DiffWindow />
      <EvolveModal />
      <MergeModal />
      <TrashModal />
      <DeleteConfirmModal />
      <SettingsModal />
    </div>
  );
};
export default App;
