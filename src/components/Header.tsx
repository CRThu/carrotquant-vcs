import React, { useState, useRef, useEffect, useMemo } from 'react';
import {
  Plus,
  Trash2,
  Settings,
  Search,
  FolderOpen,
  ChevronDown,
  X,
  FolderPlus,
  LogOut,
} from 'lucide-react';
import { useWorkspaceStore } from '../store/workspaceStore';
import { DirectoryPickerModal } from '../features/modals/DirectoryPickerModal';

export const Header: React.FC = () => {
  const {
    overview,
    searchQuery,
    setSearchQuery,
    selectVersion,
    setEvolveModalOpen,
    setTrashModalOpen,
    setSettingsModalOpen,
    openWorkspace,
    closeWorkspace,
    removeRecentWorkspace,
  } = useWorkspaceStore();

  const [isDropdownOpen, setIsDropdownOpen] = useState(false);
  const [isPickerOpen, setIsPickerOpen] = useState(false);
  const [isSearchFocused, setIsSearchFocused] = useState(false);

  const dropdownRef = useRef<HTMLDivElement>(null);
  const searchContainerRef = useRef<HTMLDivElement>(null);

  const workspaceName = overview?.workspace?.workspace_name || '未打开工作区';
  const currentPath = overview?.workspace_path || '';
  const recentWorkspaces = overview?.recent_workspaces || [];

  // 点击外部关闭下拉
  useEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(e.target as Node)) {
        setIsDropdownOpen(false);
      }
      if (searchContainerRef.current && !searchContainerRef.current.contains(e.target as Node)) {
        setIsSearchFocused(false);
      }
    };
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, []);

  const handleSelectWorkspace = async (path: string) => {
    setIsDropdownOpen(false);
    if (path !== currentPath) {
      try {
        await openWorkspace(path);
      } catch (err) {
        console.error('切换工作区失败:', err);
      }
    }
  };

  const handleRemoveRecent = async (e: React.MouseEvent, path: string) => {
    e.stopPropagation();
    await removeRecentWorkspace(path);
  };

  const handleCleanInvalid = async (e: React.MouseEvent) => {
    e.stopPropagation();
    await removeRecentWorkspace(undefined, true);
  };

  const handleCloseWorkspace = async () => {
    setIsDropdownOpen(false);
    try {
      await closeWorkspace();
    } catch (err) {
      console.error('关闭工作区失败:', err);
    }
  };

  // 搜索实时匹配列表
  const matchingVersions = useMemo(() => {
    if (!searchQuery.trim() || !overview?.workspace?.versions) return [];
    const q = searchQuery.toLowerCase();
    return Object.entries(overview.workspace.versions)
      .filter(([id, meta]) => {
        return (
          id.toLowerCase().includes(q) ||
          meta.branch.toLowerCase().includes(q) ||
          meta.title.toLowerCase().includes(q) ||
          meta.summary.toLowerCase().includes(q)
        );
      })
      .map(([id, meta]) => ({ id, ...meta }));
  }, [searchQuery, overview]);

  return (
    <header className="h-13 bg-[#111827] border-b border-[#1e293b] px-4 flex items-center justify-between select-none z-20">
      {/* 工作区与下拉切换 */}
      <div className="flex items-center space-x-3">
        <div className="flex items-center space-x-2 text-emerald-400 font-semibold tracking-wide">
          <img src="/favicon.svg" alt="CarrotQuant VCS" className="w-5 h-5 object-contain" />
          <span className="text-slate-100 text-sm font-bold tracking-tight">CarrotQuant VCS</span>
        </div>

        {overview?.active && (
          <>
            <div className="h-4 w-[1px] bg-slate-800 mx-1" />

            <div className="relative" ref={dropdownRef}>
              <button
                onClick={() => setIsDropdownOpen(!isDropdownOpen)}
                className="flex items-center space-x-1.5 px-2.5 py-1 rounded bg-[#0b0f19] hover:bg-slate-800/90 border border-slate-800 text-xs font-mono text-slate-300 hover:text-white transition-colors"
                title="切换工作区"
              >
                <FolderOpen className="w-3.5 h-3.5 text-emerald-400" />
                <span className="max-w-[180px] truncate font-medium">{workspaceName}</span>
                <ChevronDown className={`w-3.5 h-3.5 text-slate-500 transition-transform ${isDropdownOpen ? 'rotate-180' : ''}`} />
              </button>

              {/* 工作区快速切换下拉 */}
              {isDropdownOpen && (
                <div className="absolute left-0 top-full mt-1.5 w-80 bg-[#111827] border border-slate-700/80 rounded-xl shadow-2xl z-50 overflow-hidden text-xs">
                  <div className="p-3 border-b border-slate-800/80 bg-[#161f30] flex items-center justify-between">
                    <div className="overflow-hidden mr-2">
                      <div className="text-slate-400 text-[10px] uppercase font-semibold tracking-wider">当前工作区</div>
                      <div className="text-slate-200 font-medium font-mono text-xs mt-0.5 truncate" title={currentPath}>
                        {currentPath}
                      </div>
                    </div>
                    <button
                      onClick={handleCloseWorkspace}
                      className="px-2 py-1 bg-slate-800 hover:bg-rose-950/80 text-slate-300 hover:text-rose-300 border border-slate-700 hover:border-rose-800/60 rounded flex items-center space-x-1 transition-colors flex-shrink-0 text-[11px]"
                      title="关闭当前工作区并返回欢迎页"
                    >
                      <LogOut className="w-3 h-3 text-rose-400" />
                      <span>关闭</span>
                    </button>
                  </div>

                  <div className="p-2 max-h-56 overflow-y-auto space-y-1">
                    <div className="px-2 py-1 flex items-center justify-between text-[11px] text-slate-400 font-medium">
                      <span>最近工作区</span>
                      {recentWorkspaces.length > 0 && (
                        <button
                          onClick={handleCleanInvalid}
                          className="text-[10px] text-slate-500 hover:text-amber-400 transition-colors"
                          title="自动清除不存在的物理路径"
                        >
                          清理失效
                        </button>
                      )}
                    </div>

                    {recentWorkspaces.map((p) => {
                      const isCurrent = p.replace(/\\/g, '/') === currentPath.replace(/\\/g, '/');
                      return (
                        <div
                          key={p}
                          onClick={() => handleSelectWorkspace(p)}
                          className={`w-full group px-2.5 py-1.5 rounded-lg flex items-center justify-between cursor-pointer transition-colors font-mono ${
                            isCurrent
                              ? 'bg-emerald-950/50 text-emerald-300 border border-emerald-800/60'
                              : 'text-slate-300 hover:bg-slate-800/80 hover:text-white'
                          }`}
                        >
                          <span className="truncate flex-1 pr-2" title={p}>
                            {p}
                          </span>
                          <button
                            onClick={(e) => handleRemoveRecent(e, p)}
                            className="opacity-0 group-hover:opacity-100 p-1 hover:bg-rose-950/80 text-slate-500 hover:text-rose-400 rounded transition-all flex-shrink-0"
                            title="从历史记录移除"
                          >
                            <X className="w-3 h-3" />
                          </button>
                        </div>
                      );
                    })}

                    {recentWorkspaces.length === 0 && (
                      <div className="p-2 text-center text-slate-500 text-[11px]">暂无其他最近工作区</div>
                    )}
                  </div>

                  <div className="p-2 border-t border-slate-800 bg-[#0b0f19] flex items-center justify-between space-x-2">
                    <button
                      onClick={() => {
                        setIsDropdownOpen(false);
                        setIsPickerOpen(true);
                      }}
                      className="flex-1 px-2.5 py-1.5 bg-[#182234] hover:bg-slate-700 text-slate-200 hover:text-white rounded-lg flex items-center justify-center space-x-1.5 border border-slate-700/60 transition-colors"
                    >
                      <FolderPlus className="w-3.5 h-3.5 text-emerald-400" />
                      <span>打开其他...</span>
                    </button>
                    <button
                      onClick={() => {
                        setIsDropdownOpen(false);
                        setSettingsModalOpen(true);
                      }}
                      className="px-2.5 py-1.5 bg-slate-800 hover:bg-slate-700 text-slate-300 hover:text-white rounded-lg flex items-center space-x-1 border border-slate-700/60 transition-colors"
                    >
                      <Settings className="w-3.5 h-3.5" />
                      <span>设置</span>
                    </button>
                  </div>
                </div>
              )}
            </div>
          </>
        )}
      </div>

      <DirectoryPickerModal
        isOpen={isPickerOpen}
        initialPath={currentPath || undefined}
        onClose={() => setIsPickerOpen(false)}
        onSelect={(selected) => openWorkspace(selected)}
      />

      {overview?.active ? (
        <>
          {/* 检索栏与实时匹配下拉 */}
          <div className="flex-1 max-w-md mx-6" ref={searchContainerRef}>
            <div className="relative">
              <Search className="w-4 h-4 absolute left-3 top-2 text-slate-500 pointer-events-none" />
              <input
                id="search-strategy-input"
                type="text"
                placeholder="搜索版本、分支或标题..."
                value={searchQuery}
                onFocus={() => setIsSearchFocused(true)}
                onChange={(e) => {
                  setSearchQuery(e.target.value);
                  setIsSearchFocused(true);
                }}
                className="w-full bg-[#0b0f19] border border-slate-800 rounded-md pl-9 pr-14 py-1.5 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-emerald-500/70 focus:ring-1 focus:ring-emerald-500/30 transition-all font-mono"
              />
              <div className="absolute right-2.5 top-1.5 flex items-center space-x-1">
                {searchQuery ? (
                  <button
                    onClick={() => setSearchQuery('')}
                    className="text-xs text-slate-500 hover:text-slate-300 px-1"
                    title="清空搜索"
                  >
                    ✕
                  </button>
                ) : (
                  <kbd className="hidden sm:inline-block px-1.5 py-0.5 text-[10px] font-mono text-slate-500 bg-slate-800/80 border border-slate-700/60 rounded select-none">
                    Ctrl F
                  </kbd>
                )}
              </div>

              {/* 实时搜索匹配下拉列表 */}
              {isSearchFocused && searchQuery.trim() && (
                <div className="absolute left-0 right-0 top-full mt-1.5 bg-[#111827] border border-slate-700/80 rounded-xl shadow-2xl z-50 overflow-hidden text-xs max-h-72 overflow-y-auto">
                  <div className="p-2 border-b border-slate-800 bg-[#161f30] text-[10px] text-slate-400 font-semibold uppercase tracking-wider flex items-center justify-between">
                    <span>匹配版本 ({matchingVersions.length})</span>
                    <span className="text-[10px] font-mono text-emerald-400/80">点击定位</span>
                  </div>
                  {matchingVersions.length > 0 ? (
                    <div className="p-1 space-y-1">
                      {matchingVersions.map((ver) => (
                        <div
                          key={ver.id}
                          onClick={() => {
                            selectVersion(ver.id);
                            setIsSearchFocused(false);
                          }}
                          className="p-2 rounded-lg bg-[#0b0f19] hover:bg-slate-800 border border-slate-800 hover:border-emerald-500/50 cursor-pointer transition-all space-y-0.5 group"
                        >
                          <div className="flex items-center justify-between">
                            <span className="font-mono font-semibold text-slate-100 group-hover:text-emerald-300 transition-colors">
                              {ver.id}
                            </span>
                            <span className="text-[10px] font-mono px-1.5 py-0.2 rounded bg-slate-800 text-emerald-400 border border-slate-700">
                              {ver.branch}
                            </span>
                          </div>
                          <div className="text-slate-300 text-xs truncate font-medium">{ver.title}</div>
                          {ver.summary && (
                            <div className="text-slate-500 text-[11px] truncate">{ver.summary}</div>
                          )}
                        </div>
                      ))}
                    </div>
                  ) : (
                    <div className="p-4 text-center text-slate-500 text-xs">未找到匹配版本</div>
                  )}
                </div>
              )}
            </div>
          </div>

          {/* 快捷操作栏 */}
          <div className="flex items-center space-x-2">
            <button
              onClick={() => setEvolveModalOpen(true)}
              className="flex items-center space-x-1.5 px-3 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-md text-xs font-medium transition-colors shadow-sm active:scale-[0.98]"
              title="新建版本"
            >
              <Plus className="w-3.5 h-3.5" />
              <span>新建</span>
            </button>

            <button
              onClick={() => setTrashModalOpen(true)}
              className="p-1.5 hover:bg-slate-800 text-slate-400 hover:text-rose-400 rounded-md border border-slate-800 hover:border-slate-700 transition-colors"
              title="回收站"
            >
              <Trash2 className="w-4 h-4" />
            </button>

            <button
              onClick={() => setSettingsModalOpen(true)}
              className="p-1.5 hover:bg-slate-800 text-slate-400 hover:text-slate-200 rounded-md border border-slate-800 hover:border-slate-700 transition-colors"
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
