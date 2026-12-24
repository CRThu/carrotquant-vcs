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
      <div className="max-w-lg w-full bg-[#111827] border border-[#1e293b] rounded-xl p-7 shadow-2xl space-y-6">
        {/* 顶部简明标题 */}
        <div className="flex items-center space-x-3.5">
          <div className="w-10 h-10 rounded-lg bg-emerald-950/60 border border-emerald-800/80 flex items-center justify-center text-emerald-400 flex-shrink-0">
            <Folder className="w-5 h-5" />
          </div>
          <div>
            <h2 className="text-base font-semibold text-slate-100 tracking-tight">打开工作区</h2>
          </div>
        </div>

        {/* 路径输入与浏览/打开组合控件 */}
        <div className="space-y-2">
          <div className="flex space-x-2">
            <input
              type="text"
              value={inputPath}
              onChange={(e) => setInputPath(e.target.value)}
              placeholder="工作区绝对路径"
              className="flex-1 bg-[#0b0f19] border border-slate-800 rounded-lg px-3 py-2 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500/70 focus:ring-1 focus:ring-emerald-500/30 transition-all placeholder:text-slate-600"
              onKeyDown={(e) => e.key === 'Enter' && handleOpen(inputPath)}
            />
            <button
              onClick={() => setIsPickerOpen(true)}
              className="px-3 py-2 bg-[#182234] hover:bg-slate-700 text-slate-200 hover:text-white rounded-lg text-xs font-mono font-medium flex items-center justify-center border border-slate-700/60 transition-colors flex-shrink-0 active:scale-[0.98]"
              title="选择目录"
            >
              ...
            </button>
            <button
              onClick={() => handleOpen(inputPath)}
              disabled={!inputPath.trim()}
              className="px-4 py-2 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 disabled:hover:bg-emerald-600 text-white rounded-lg text-xs font-medium flex items-center space-x-1 transition-colors flex-shrink-0 shadow-sm active:scale-[0.98]"
            >
              <span>打开</span>
              <ArrowRight className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        <DirectoryPickerModal
          isOpen={isPickerOpen}
          initialPath={inputPath || undefined}
          onClose={() => setIsPickerOpen(false)}
          onSelect={(selected) => setInputPath(selected)}
        />

        {/* 最近工作区列表 */}
        <div className="space-y-2 pt-3 border-t border-[#1e293b]">
          <div className="flex items-center justify-between text-xs text-slate-400 font-medium">
            <div className="flex items-center space-x-1.5">
              <History className="w-3.5 h-3.5 text-slate-500" />
              <span>最近工作区</span>
            </div>
            {overview?.recent_workspaces && overview.recent_workspaces.length > 0 && (
              <button
                onClick={handleCleanInvalid}
                className="text-[11px] text-slate-500 hover:text-amber-400 transition-colors"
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
                  className="w-full text-left px-3 py-2 bg-[#0b0f19] hover:bg-slate-800/80 border border-slate-800/80 hover:border-slate-700 rounded-lg truncate text-slate-300 hover:text-white transition-colors flex items-center justify-between group cursor-pointer"
                >
                  <span className="truncate flex-1 pr-2">{p}</span>
                  <div className="flex items-center space-x-1.5 flex-shrink-0">
                    <button
                      onClick={(e) => handleRemove(e, p)}
                      className="opacity-0 group-hover:opacity-100 p-1 text-slate-500 hover:text-rose-400 hover:bg-rose-950/60 rounded transition-all"
                      title="从历史记录移除"
                    >
                      <X className="w-3.5 h-3.5" />
                    </button>
                    <FolderOpen className="w-3.5 h-3.5 text-slate-500 group-hover:text-emerald-400 transition-colors" />
                  </div>
                </div>
              ))}
            </div>
          ) : (
            <div className="py-2.5 text-center text-slate-500 font-sans text-xs bg-[#0b0f19] rounded-lg border border-slate-800/60">
              暂无历史工作区
            </div>
          )}
        </div>
      </div>
    </div>
  );
};

