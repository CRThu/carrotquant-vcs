import React from 'react';
import { FolderOpen, History, LogOut, RefreshCw, Trash2 } from 'lucide-react';
import { WorkspaceOverview } from '../../types';
import { DirectoryPickerModal } from '../modals/DirectoryPickerModal';

interface WorkspaceTabProps {
  overview: WorkspaceOverview | null;
  workspacePathInput: string;
  setWorkspacePathInput: (v: string) => void;
  workspaceName: string;
  setWorkspaceName: (v: string) => void;
  recentWorkspaces: string[];
  isSwitching: boolean;
  isReindexing: boolean;
  isPickerOpen: boolean;
  setIsPickerOpen: (open: boolean) => void;
  onSwitchWorkspace: () => void;
  onOpenRecent: (path: string) => void;
  onRemoveRecent: (path: string) => void;
  onCleanInvalidRecent: () => void;
  onReindex: () => void;
  onCloseWorkspace: () => void;
}

export const WorkspaceTab: React.FC<WorkspaceTabProps> = ({
  overview,
  workspacePathInput,
  setWorkspacePathInput,
  workspaceName,
  setWorkspaceName,
  recentWorkspaces,
  isSwitching,
  isReindexing,
  isPickerOpen,
  setIsPickerOpen,
  onSwitchWorkspace,
  onOpenRecent,
  onRemoveRecent,
  onCleanInvalidRecent,
  onReindex,
  onCloseWorkspace,
}) => (
  <div className="space-y-5">
    {overview?.active ? (
      <div className="p-3.5 bg-canvas border border-line rounded-lg flex items-center justify-between gap-3">
        <div className="space-y-0.5 min-w-0">
          <div className="text-[10px] text-ink-muted uppercase font-semibold tracking-wider">当前工作区</div>
          <div className="text-ink font-mono text-xs truncate" title={overview.workspace_path || ''}>
            {overview.workspace_path}
          </div>
        </div>
        <div className="flex items-center space-x-2 shrink-0">
          <button
            type="button"
            onClick={onReindex}
            disabled={isReindexing}
            className="px-2.5 py-1.5 bg-surface hover:bg-hover text-ink border border-line rounded flex items-center space-x-1 transition-colors"
            title="扫描物理目录并修复索引"
          >
            <RefreshCw className={`w-3 h-3 ${isReindexing ? 'animate-spin text-accent' : 'text-ink-muted'}`} />
            <span>{isReindexing ? '正在重建...' : '重建索引'}</span>
          </button>
          <button
            type="button"
            onClick={onCloseWorkspace}
            className="px-2.5 py-1.5 bg-surface hover:bg-danger-soft text-ink-secondary hover:text-danger-fg border border-line hover:border-danger-border rounded flex items-center space-x-1 transition-colors"
            title="关闭当前工作区回到欢迎页"
          >
            <LogOut className="w-3 h-3" />
            <span>关闭工作区</span>
          </button>
        </div>
      </div>
    ) : (
      <div className="p-3 bg-canvas border border-line rounded-lg text-ink-muted text-xs">
        当前未打开工作区
      </div>
    )}

    <div className="space-y-1.5">
      <label className="text-ink font-semibold flex items-center space-x-1.5">
        <FolderOpen className="w-3.5 h-3.5 text-ink-muted" />
        <span>打开/切换工作区</span>
      </label>
      <div className="flex space-x-2 font-mono">
        <input
          type="text"
          value={workspacePathInput}
          onChange={(e) => setWorkspacePathInput(e.target.value)}
          placeholder="工作区绝对路径"
          className="flex-1 bg-canvas border border-line rounded px-3 py-1.5 text-xs text-ink focus:outline-none focus:border-accent"
        />
        <button
          type="button"
          onClick={() => setIsPickerOpen(true)}
          className="px-3 py-1.5 bg-surface hover:bg-hover text-ink rounded font-mono text-xs font-medium flex items-center justify-center border border-line transition-colors"
          title="选择目录"
        >
          ...
        </button>
        <button
          type="button"
          onClick={onSwitchWorkspace}
          disabled={isSwitching || !workspacePathInput.trim()}
          className="px-3.5 py-1.5 bg-accent hover:bg-accent-hover disabled:opacity-40 text-white rounded font-sans font-medium transition-colors"
        >
          {isSwitching ? '正在切换...' : '打开'}
        </button>
      </div>
    </div>

    <DirectoryPickerModal
      isOpen={isPickerOpen}
      initialPath={workspacePathInput || undefined}
      onClose={() => setIsPickerOpen(false)}
      onSelect={(selected) => setWorkspacePathInput(selected)}
    />

    <div className="space-y-1.5">
      <label className="text-ink font-semibold">工作区名称</label>
      <input
        type="text"
        value={workspaceName}
        onChange={(e) => setWorkspaceName(e.target.value)}
        placeholder="工作区名称"
        className="w-full bg-canvas border border-line rounded px-3 py-1.5 text-xs text-ink focus:outline-none focus:border-accent"
      />
    </div>

    <div className="space-y-2 pt-3 border-t border-line">
      <div className="flex items-center justify-between">
        <label className="text-ink font-semibold flex items-center space-x-1.5 tabular-nums">
          <History className="w-3.5 h-3.5 text-ink-muted" />
          <span>历史工作区 ({recentWorkspaces.length})</span>
        </label>
        {recentWorkspaces.length > 0 && (
          <button
            type="button"
            onClick={onCleanInvalidRecent}
            className="text-[11px] text-ink-muted hover:text-warn-fg transition-colors"
          >
            清理失效路径
          </button>
        )}
      </div>

      <div className="space-y-1.5 max-h-40 overflow-y-auto font-mono text-xs pr-1">
        {recentWorkspaces.map((p) => {
          const isCurrent = p.replace(/\\/g, '/') === (overview?.workspace_path || '').replace(/\\/g, '/');
          return (
            <div
              key={p}
              className={`p-2 rounded-lg border flex items-center justify-between transition-colors ${
                isCurrent
                  ? 'bg-accent-soft border-accent-border text-accent'
                  : 'bg-canvas border-line-muted text-ink-secondary hover:border-line'
              }`}
            >
              <span className="truncate flex-1 pr-2" title={p}>
                {p}
              </span>
              <div className="flex items-center space-x-1.5 flex-shrink-0">
                {!isCurrent && (
                  <button
                    type="button"
                    onClick={() => onOpenRecent(p)}
                    className="px-2 py-0.5 bg-surface hover:bg-hover text-ink border border-line rounded text-[11px] font-sans transition-colors"
                  >
                    打开
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => onRemoveRecent(p)}
                  className="p-1 text-ink-muted hover:text-danger-fg hover:bg-danger-soft rounded transition-colors"
                  title="从历史记录移除"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          );
        })}
        {recentWorkspaces.length === 0 && (
          <div className="p-3 text-center text-ink-muted text-[11px]">暂无历史工作区记录</div>
        )}
      </div>
    </div>
  </div>
);
