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
  Monitor,
  Sun,
  Moon,
} from 'lucide-react';
import { useWorkspaceStore } from '../store/workspaceStore';
import { DirectoryPickerModal } from '../features/modals/DirectoryPickerModal';
import { matchesVersionSearch } from '../utils/versionUtils';
import { useTheme } from '../utils/theme';

const THEME_LABELS = {
  system: '主题: 跟随系统 (点击切换)',
  light: '主题: 浅色 (点击切换)',
  dark: '主题: 深色 (点击切换)',
} as const;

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
  const { preference, cycleTheme } = useTheme();

  const [isDropdownOpen, setIsDropdownOpen] = useState(false);
  const [isPickerOpen, setIsPickerOpen] = useState(false);
  const [isSearchFocused, setIsSearchFocused] = useState(false);

  const dropdownRef = useRef<HTMLDivElement>(null);
  const searchContainerRef = useRef<HTMLDivElement>(null);

  const workspaceName = overview?.workspace?.workspace_name || '未打开工作区';
  const currentPath = overview?.workspace_path || '';
  const recentWorkspaces = overview?.recent_workspaces || [];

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
    await closeWorkspace();
  };

  const matchingVersions = useMemo(() => {
    if (!searchQuery.trim() || !overview?.workspace?.versions) return [];
    return Object.entries(overview.workspace.versions)
      .filter(([id, meta]) => matchesVersionSearch(id, meta, searchQuery))
      .map(([id, meta]) => ({ id, ...meta }));
  }, [searchQuery, overview]);

  const ThemeIcon = preference === 'light' ? Sun : preference === 'dark' ? Moon : Monitor;

  return (
    <header className="h-11 bg-surface border-b border-line px-3 flex items-center justify-between select-none z-20 shrink-0">
      {/* 工作区与下拉切换 */}
      <div className="flex items-center space-x-3">
        <div className="flex items-center space-x-2">
          <img src="/favicon.svg" alt="CarrotQuant VCS" className="w-5 h-5 object-contain" />
          <span className="text-ink text-sm font-semibold tracking-tight">CarrotQuant VCS</span>
        </div>

        {overview?.active && (
          <>
            <div className="h-4 w-[1px] bg-line mx-1" />

            <div className="relative" ref={dropdownRef}>
              <button
                onClick={() => setIsDropdownOpen(!isDropdownOpen)}
                className="flex items-center space-x-1.5 px-2.5 py-1 rounded bg-canvas hover:bg-hover border border-line text-xs font-mono text-ink-secondary hover:text-ink transition-colors"
                title="切换工作区"
              >
                <FolderOpen className="w-3.5 h-3.5 text-ink-muted" />
                <span className="max-w-[180px] truncate font-medium">{workspaceName}</span>
                <ChevronDown className={`w-3.5 h-3.5 text-ink-muted transition-transform ${isDropdownOpen ? 'rotate-180' : ''}`} />
              </button>

              {isDropdownOpen && (
                <div className="absolute left-0 top-full mt-1.5 w-80 bg-surface border border-line rounded-xl shadow-lg z-50 overflow-hidden text-xs">
                  <div className="p-3 border-b border-line-muted bg-subtle flex items-center justify-between">
                    <div className="overflow-hidden mr-2">
                      <div className="text-ink-muted text-[10px] uppercase font-semibold tracking-wider">当前工作区</div>
                      <div className="text-ink font-medium font-mono text-xs mt-0.5 truncate" title={currentPath}>
                        {currentPath}
                      </div>
                    </div>
                    <button
                      onClick={handleCloseWorkspace}
                      className="px-2 py-1 bg-surface hover:bg-danger-soft text-ink-secondary hover:text-danger-fg border border-line hover:border-danger-border rounded flex items-center space-x-1 transition-colors flex-shrink-0 text-[11px]"
                      title="关闭当前工作区并返回欢迎页"
                    >
                      <LogOut className="w-3 h-3" />
                      <span>关闭</span>
                    </button>
                  </div>

                  <div className="p-2 max-h-56 overflow-y-auto space-y-1">
                    <div className="px-2 py-1 flex items-center justify-between text-[11px] text-ink-muted font-medium">
                      <span>最近工作区</span>
                      {recentWorkspaces.length > 0 && (
                        <button
                          onClick={handleCleanInvalid}
                          className="text-[10px] text-ink-muted hover:text-warn-fg transition-colors"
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
                              ? 'bg-accent-soft text-accent border border-accent-border'
                              : 'text-ink-secondary hover:bg-hover hover:text-ink border border-transparent'
                          }`}
                        >
                          <span className="truncate flex-1 pr-2" title={p}>
                            {p}
                          </span>
                          <button
                            onClick={(e) => handleRemoveRecent(e, p)}
                            className="opacity-0 group-hover:opacity-100 p-1 hover:bg-danger-soft text-ink-muted hover:text-danger-fg rounded transition-all flex-shrink-0"
                            title="从历史记录移除"
                          >
                            <X className="w-3 h-3" />
                          </button>
                        </div>
                      );
                    })}

                    {recentWorkspaces.length === 0 && (
                      <div className="p-2 text-center text-ink-muted text-[11px]">暂无其他最近工作区</div>
                    )}
                  </div>

                  <div className="p-2 border-t border-line-muted bg-subtle flex items-center justify-between space-x-2">
                    <button
                      onClick={() => {
                        setIsDropdownOpen(false);
                        setIsPickerOpen(true);
                      }}
                      className="flex-1 px-2.5 py-1.5 bg-surface hover:bg-hover text-ink rounded-lg flex items-center justify-center space-x-1.5 border border-line transition-colors"
                    >
                      <FolderPlus className="w-3.5 h-3.5 text-ink-muted" />
                      <span>打开其他...</span>
                    </button>
                    <button
                      onClick={() => {
                        setIsDropdownOpen(false);
                        setSettingsModalOpen(true);
                      }}
                      className="px-2.5 py-1.5 bg-surface hover:bg-hover text-ink-secondary hover:text-ink rounded-lg flex items-center space-x-1 border border-line transition-colors"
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
        onSelect={(selected) => {
          openWorkspace(selected).catch(() => {
            // 错误已写入 store.error 并由全局提示栏展示
          });
        }}
      />

      {overview?.active ? (
        <>
          <div className="flex-1 max-w-md mx-6" ref={searchContainerRef}>
            <div className="relative">
              <Search className="w-3.5 h-3.5 absolute left-3 top-2 text-ink-muted pointer-events-none" />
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
                className="w-full bg-canvas border border-line rounded-md pl-8 pr-14 py-1 text-xs text-ink placeholder-ink-muted focus:outline-none focus:border-accent focus:ring-1 focus:ring-accent-border transition-colors font-mono"
              />
              <div className="absolute right-2 top-1 flex items-center space-x-1">
                {searchQuery ? (
                  <button
                    onClick={() => setSearchQuery('')}
                    className="text-xs text-ink-muted hover:text-ink px-1"
                    title="清空搜索"
                  >
                    ✕
                  </button>
                ) : (
                  <kbd className="hidden sm:inline-block px-1.5 py-0.5 text-[10px] font-mono text-ink-muted bg-subtle border border-line rounded select-none">
                    Ctrl F
                  </kbd>
                )}
              </div>

              {isSearchFocused && searchQuery.trim() && (
                <div className="absolute left-0 right-0 top-full mt-1.5 bg-surface border border-line rounded-xl shadow-lg z-50 overflow-hidden text-xs max-h-72 overflow-y-auto">
                  <div className="p-2 border-b border-line-muted bg-subtle text-[10px] text-ink-muted font-semibold uppercase tracking-wider flex items-center justify-between">
                    <span>匹配版本 ({matchingVersions.length})</span>
                    <span className="text-[10px] font-mono text-accent">点击定位</span>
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
                          className="p-2 rounded-lg bg-canvas hover:bg-hover border border-line-muted hover:border-accent-border cursor-pointer transition-colors space-y-0.5 group"
                        >
                          <div className="flex items-center justify-between">
                            <span className="font-mono font-semibold text-ink group-hover:text-accent transition-colors tabular-nums">
                              {ver.id}
                            </span>
                            <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-surface text-ink-secondary border border-line">
                              {ver.branch}
                            </span>
                          </div>
                          <div className="text-ink-secondary text-xs truncate font-medium">{ver.title}</div>
                          {ver.summary && (
                            <div className="text-ink-muted text-[11px] truncate">{ver.summary}</div>
                          )}
                        </div>
                      ))}
                    </div>
                  ) : (
                    <div className="p-4 text-center text-ink-muted text-xs">未找到匹配版本</div>
                  )}
                </div>
              )}
            </div>
          </div>

          <div className="flex items-center space-x-1.5">
            <button
              onClick={() => setEvolveModalOpen(true)}
              className="p-1.5 hover:bg-hover text-ink-muted hover:text-ink rounded-md border border-line transition-colors"
              title="新建版本"
            >
              <Plus className="w-4 h-4" />
            </button>

            <button
              onClick={() => setTrashModalOpen(true)}
              className="p-1.5 hover:bg-hover text-ink-muted hover:text-danger-fg rounded-md border border-line transition-colors"
              title="回收站"
            >
              <Trash2 className="w-4 h-4" />
            </button>

            <button
              type="button"
              onClick={cycleTheme}
              className="p-1.5 hover:bg-hover text-ink-muted hover:text-ink rounded-md border border-line transition-colors"
              title={THEME_LABELS[preference]}
              aria-label="切换主题"
            >
              <ThemeIcon className="w-4 h-4" />
            </button>

            <button
              onClick={() => setSettingsModalOpen(true)}
              className="p-1.5 hover:bg-hover text-ink-muted hover:text-ink rounded-md border border-line transition-colors"
              title="设置"
            >
              <Settings className="w-4 h-4" />
            </button>
          </div>
        </>
      ) : (
        <div className="flex items-center space-x-1.5">
          <button
            type="button"
            onClick={cycleTheme}
            className="p-1.5 hover:bg-hover text-ink-muted hover:text-ink rounded-md border border-transparent hover:border-line transition-colors"
            title={THEME_LABELS[preference]}
            aria-label="切换主题"
          >
            <ThemeIcon className="w-4 h-4" />
          </button>
          <button
            onClick={() => setSettingsModalOpen(true)}
            className="p-1.5 hover:bg-hover text-ink-muted hover:text-ink rounded-md border border-transparent hover:border-line transition-colors"
            title="设置"
          >
            <Settings className="w-4 h-4" />
          </button>
        </div>
      )}
    </header>
  );
};
