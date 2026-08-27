import React from 'react';
import {
  GitBranch,
  Plus,
  GitMerge,
  RotateCw,
  Trash2,
  Settings,
  Search,
  FolderOpen,
} from 'lucide-react';
import { useWorkspaceStore } from '../store/workspaceStore';

export const Header: React.FC = () => {
  const {
    overview,
    searchQuery,
    setSearchQuery,
    setEvolveModalOpen,
    setMergeModalOpen,
    setTrashModalOpen,
    setSettingsModalOpen,
    reindex,
    isLoading,
  } = useWorkspaceStore();

  const activeBranch = overview?.workspace?.active_branch || 'main';
  const workspaceName = overview?.workspace?.workspace_name || '未打开工作区';

  const getBranchBadgeStyle = (branch: string) => {
    if (branch === 'main') {
      return 'bg-emerald-950/60 text-emerald-400 border-emerald-800/60';
    }
    if (branch.includes('rsi')) {
      return 'bg-amber-950/60 text-amber-400 border-amber-800/60';
    }
    if (branch.includes('atr')) {
      return 'bg-sky-950/60 text-sky-400 border-sky-800/60';
    }
    return 'bg-purple-950/60 text-purple-400 border-purple-800/60';
  };

  return (
    <header className="h-13 bg-[#111827] border-b border-[#1e293b] px-4 flex items-center justify-between select-none z-20">
      {/* 工作区与活动分支 */}
      <div className="flex items-center space-x-3">
        <div className="flex items-center space-x-2 text-emerald-400 font-semibold tracking-wide">
          <img src="/favicon.svg" alt="CarrotQuant VCS" className="w-5 h-5 object-contain" />
          <span className="text-slate-100 text-sm font-bold tracking-tight">CarrotQuant VCS</span>
        </div>

        {overview?.active && (
          <>
            <div className="h-4 w-[1px] bg-slate-800 mx-1" />

            <button
              onClick={() => setSettingsModalOpen(true)}
              className="flex items-center space-x-1.5 px-2.5 py-1 rounded bg-[#0b0f19] hover:bg-slate-800/90 border border-slate-800 text-xs font-mono text-slate-300 hover:text-white transition-colors"
              title="工作区设置"
            >
              <FolderOpen className="w-3.5 h-3.5 text-slate-400" />
              <span className="max-w-[180px] truncate font-medium">{workspaceName}</span>
            </button>

            <button
              onClick={() => setSearchQuery(searchQuery === activeBranch ? '' : activeBranch)}
              className={`flex items-center space-x-1 px-2 py-0.5 rounded border text-xs font-mono font-medium transition-all hover:opacity-90 active:scale-[0.98] ${getBranchBadgeStyle(
                activeBranch
              )}`}
              title="按当前分支过滤"
            >
              <GitBranch className="w-3 h-3" />
              <span>{activeBranch}</span>
            </button>
          </>
        )}
      </div>

      {overview?.active ? (
        <>
          {/* 检索栏 */}
          <div className="flex-1 max-w-md mx-6">
            <div className="relative">
              <Search className="w-4 h-4 absolute left-3 top-2 text-slate-500" />
              <input
                id="search-strategy-input"
                type="text"
                placeholder="搜索版本、分支或标题..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                className="w-full bg-[#0b0f19] border border-slate-800 rounded-md pl-9 pr-14 py-1.5 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-emerald-500/70 focus:ring-1 focus:ring-emerald-500/30 transition-all font-mono"
              />
              <div className="absolute right-2.5 top-1.5 flex items-center space-x-1">
                {searchQuery ? (
                  <button
                    onClick={() => setSearchQuery('')}
                    className="text-xs text-slate-500 hover:text-slate-300 px-1"
                  >
                    ✕
                  </button>
                ) : (
                  <kbd className="hidden sm:inline-block px-1.5 py-0.5 text-[10px] font-mono text-slate-500 bg-slate-800/80 border border-slate-700/60 rounded">
                    Ctrl F
                  </kbd>
                )}
              </div>
            </div>
          </div>

          {/* 快捷操作栏 */}
          <div className="flex items-center space-x-2">
            <button
              onClick={() => setEvolveModalOpen(true)}
              className="flex items-center space-x-1.5 px-3 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded text-xs font-medium transition-colors shadow-sm active:scale-[0.98]"
            >
              <Plus className="w-3.5 h-3.5" />
              <span>新建版本</span>
            </button>

            <button
              onClick={() => setMergeModalOpen(true)}
              className="flex items-center space-x-1.5 px-3 py-1.5 bg-[#182234] hover:bg-slate-700 border border-slate-700/60 text-slate-200 rounded text-xs font-medium transition-colors active:scale-[0.98]"
            >
              <GitMerge className="w-3.5 h-3.5 text-purple-400" />
              <span>合并分支</span>
            </button>

            <div className="h-4 w-[1px] bg-slate-800 mx-1" />

            <button
              onClick={() => reindex()}
              disabled={isLoading}
              className="p-1.5 hover:bg-slate-800 text-slate-400 hover:text-slate-200 rounded border border-transparent hover:border-slate-700/60 transition-colors"
              title="重新扫描索引"
            >
              <RotateCw className={`w-4 h-4 ${isLoading ? 'animate-spin text-emerald-400' : ''}`} />
            </button>

            <button
              onClick={() => setTrashModalOpen(true)}
              className="p-1.5 hover:bg-slate-800 text-slate-400 hover:text-rose-400 rounded border border-transparent hover:border-slate-700/60 transition-colors"
              title="回收站"
            >
              <Trash2 className="w-4 h-4" />
            </button>

            <button
              onClick={() => setSettingsModalOpen(true)}
              className="p-1.5 hover:bg-slate-800 text-slate-400 hover:text-slate-200 rounded border border-transparent hover:border-slate-700/60 transition-colors"
              title="设置"
            >
              <Settings className="w-4 h-4" />
            </button>
          </div>
        </>
      ) : (
        <div className="flex items-center space-x-2">
          <button
            onClick={() => setSettingsModalOpen(true)}
            className="p-1.5 hover:bg-slate-800 text-slate-400 hover:text-slate-200 rounded border border-transparent hover:border-slate-700 transition-colors"
            title="设置"
          >
            <Settings className="w-4 h-4" />
          </button>
        </div>
      )}
    </header>
  );
};

