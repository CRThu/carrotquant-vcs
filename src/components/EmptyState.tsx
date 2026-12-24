import React, { useState } from 'react';
import { Folder, FolderOpen, History, ArrowRight, X } from 'lucide-react';
import { useWorkspaceStore } from '../store/workspaceStore';
import { DirectoryPickerModal } from '../features/modals/DirectoryPickerModal';

export const EmptyState: React.FC = () => {
  const { overview, openWorkspace, removeRecentWorkspace } = useWorkspaceStore();
  const [inputPath, setInputPath] = useState('');
  const [isPickerOpen, setIsPickerOpen] = useState(false);

  const handleOpen = async (path: string) => {
    if (path.trim()) {
      try {
        await openWorkspace(path.trim());
      } catch {
        // 错误已写入 store.error 并由全局提示栏展示
      }
    }
  };

  const handleRemove = async (e: React.MouseEvent, path: string) => {
    e.stopPropagation();
    await removeRecentWorkspace(path);
  };

  const handleCleanInvalid = async () => {
    await removeRecentWorkspace(undefined, true);
  };

  return (
    <div className="flex-1 h-full flex flex-col items-center justify-center p-6 bg-dot-grid select-none">
      <div className="max-w-lg w-full bg-surface border border-line rounded-xl p-7 shadow-sm space-y-6">
        <div className="flex items-center space-x-3.5">
          <div className="w-9 h-9 rounded-lg bg-accent-soft border border-accent-border flex items-center justify-center text-accent flex-shrink-0">
            <Folder className="w-4 h-4" />
          </div>
          <h2 className="text-base font-semibold text-ink tracking-tight">打开工作区</h2>
        </div>

        <div className="flex space-x-2">
          <input
            type="text"
            value={inputPath}
            onChange={(e) => setInputPath(e.target.value)}
            placeholder="工作区绝对路径"
            className="flex-1 bg-canvas border border-line rounded-lg px-3 py-2 text-xs text-ink font-mono focus:outline-none focus:border-accent focus:ring-1 focus:ring-accent-border transition-colors placeholder:text-ink-muted"
            onKeyDown={(e) => e.key === 'Enter' && handleOpen(inputPath)}
          />
          <button
            onClick={() => setIsPickerOpen(true)}
            className="px-3 py-2 bg-subtle hover:bg-hover text-ink-secondary hover:text-ink rounded-lg text-xs font-mono font-medium flex items-center justify-center border border-line transition-colors flex-shrink-0"
            title="选择目录"
          >
            ...
          </button>
          <button
            onClick={() => handleOpen(inputPath)}
            disabled={!inputPath.trim()}
            className="px-4 py-2 bg-accent hover:bg-accent-hover disabled:bg-subtle disabled:text-ink-muted disabled:border-line border border-transparent text-white rounded-lg text-xs font-medium flex items-center space-x-1 transition-colors flex-shrink-0"
          >
            <span>打开</span>
            <ArrowRight className="w-3.5 h-3.5" />
          </button>
        </div>

        <DirectoryPickerModal
          isOpen={isPickerOpen}
          initialPath={inputPath || undefined}
          onClose={() => setIsPickerOpen(false)}
          onSelect={(selected) => setInputPath(selected)}
        />

        <div className="space-y-2 pt-3 border-t border-line">
          <div className="flex items-center justify-between text-xs text-ink-muted font-medium">
            <div className="flex items-center space-x-1.5">
              <History className="w-3.5 h-3.5" />
              <span>最近工作区</span>
            </div>
            {overview?.recent_workspaces && overview.recent_workspaces.length > 0 && (
              <button
                onClick={handleCleanInvalid}
                className="text-[11px] text-ink-muted hover:text-warn-fg transition-colors"
                title="清除不存在的物理路径"
              >
                清理失效路径
              </button>
            )}
          </div>
          {overview?.recent_workspaces && overview.recent_workspaces.length > 0 ? (
            <div className="space-y-1.5 max-h-48 overflow-y-auto font-mono text-xs pr-1">
              {overview.recent_workspaces.map((p) => (
                <div
                  key={p}
                  onClick={() => handleOpen(p)}
                  className="w-full text-left px-3 py-2 bg-canvas hover:bg-hover border border-line-muted hover:border-line rounded-lg truncate text-ink-secondary hover:text-ink transition-colors flex items-center justify-between group cursor-pointer"
                >
                  <span className="truncate flex-1 pr-2">{p}</span>
                  <div className="flex items-center space-x-1.5 flex-shrink-0">
                    <button
                      onClick={(e) => handleRemove(e, p)}
                      className="opacity-0 group-hover:opacity-100 p-1 text-ink-muted hover:text-danger-fg hover:bg-danger-soft rounded transition-all"
                      title="从历史记录移除"
                    >
                      <X className="w-3.5 h-3.5" />
                    </button>
                    <FolderOpen className="w-3.5 h-3.5 text-ink-muted group-hover:text-accent transition-colors" />
                  </div>
                </div>
              ))}
            </div>
          ) : (
            <div className="py-2.5 text-center text-ink-muted font-sans text-xs bg-canvas rounded-lg border border-line-muted">
              暂无历史工作区
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
