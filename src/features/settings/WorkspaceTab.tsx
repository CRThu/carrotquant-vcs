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
      <div className="p-3.5 bg-[#0b0f19] border border-slate-800 rounded-lg flex items-center justify-between">
        <div className="space-y-0.5 max-w-[400px]">
          <div className="text-[10px] text-slate-400 uppercase font-semibold tracking-wider">当前工作区</div>
          <div className="text-slate-200 font-mono text-xs truncate" title={overview.workspace_path || ''}>
            {overview.workspace_path}
          </div>
        </div>
        <div className="flex items-center space-x-2">
          <button
            type="button"
            onClick={onReindex}
            disabled={isReindexing}
            className="px-2.5 py-1.5 bg-[#182234] hover:bg-slate-700 text-slate-200 hover:text-white border border-slate-700/60 rounded flex items-center space-x-1 transition-colors"
            title="扫描物理目录并修复索引"
          >
            <RefreshCw className={`w-3 h-3 ${isReindexing ? 'animate-spin text-emerald-400' : ''}`} />
            <span>{isReindexing ? '正在重建...' : '重建索引'}</span>
          </button>
          <button
            type="button"
            onClick={onCloseWorkspace}
            className="px-2.5 py-1.5 bg-slate-800 hover:bg-rose-950/80 text-slate-300 hover:text-rose-300 border border-slate-700 hover:border-rose-800/60 rounded flex items-center space-x-1 transition-colors"
            title="关闭当前工作区回到欢迎页"
          >
            <LogOut className="w-3 h-3 text-rose-400" />
            <span>关闭工作区</span>
          </button>
        </div>
      </div>
    ) : (
      <div className="p-3 bg-[#0b0f19] border border-slate-800 rounded-lg text-slate-400 text-xs">
        当前未打开工作区
      </div>
    )}

    <div className="space-y-1.5">
      <label className="text-slate-300 font-semibold flex items-center space-x-1.5">
        <FolderOpen className="w-3.5 h-3.5 text-emerald-400" />
        <span>打开/切换工作区</span>
      </label>
      <div className="flex space-x-2 font-mono">
        <input
          type="text"
          value={workspacePathInput}
          onChange={(e) => setWorkspacePathInput(e.target.value)}
          placeholder="工作区绝对路径"
          className="flex-1 bg-[#0b0f19] border border-slate-700/80 rounded px-3 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
        />
        <button
          type="button"
          onClick={() => setIsPickerOpen(true)}
          className="px-3 py-1.5 bg-[#182234] hover:bg-slate-700 text-slate-200 hover:text-white rounded font-mono text-xs font-medium flex items-center justify-center border border-slate-700/60 transition-colors"
          title="选择目录"
        >
          ...
        </button>
        <button
          type="button"
          onClick={onSwitchWorkspace}
          disabled={isSwitching || !workspacePathInput.trim()}
          className="px-3.5 py-1.5 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white rounded font-sans font-medium transition-colors"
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
      <label className="text-slate-300 font-semibold">工作区名称</label>
      <input
        type="text"
        value={workspaceName}
        onChange={(e) => setWorkspaceName(e.target.value)}
        placeholder="工作区名称"
        className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-3 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
      />
    </div>

    <div className="space-y-2 pt-3 border-t border-[#1e293b]">
      <div className="flex items-center justify-between">
        <label className="text-slate-300 font-semibold flex items-center space-x-1.5">
          <History className="w-3.5 h-3.5 text-emerald-400" />
          <span>历史工作区 ({recentWorkspaces.length})</span>
        </label>
        {recentWorkspaces.length > 0 && (
          <button
            type="button"
            onClick={onCleanInvalidRecent}
            className="text-[11px] text-slate-400 hover:text-amber-400 transition-colors"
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
                  ? 'bg-emerald-950/50 border-emerald-800/60 text-emerald-300'
                  : 'bg-[#0b0f19] border-slate-800 text-slate-300 hover:border-slate-700'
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
                    className="px-2 py-0.5 bg-slate-800 hover:bg-slate-700 text-slate-200 hover:text-white rounded text-[11px] font-sans transition-colors"
                  >
                    打开
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => onRemoveRecent(p)}
                  className="p-1 text-slate-500 hover:text-rose-400 hover:bg-rose-950/60 rounded transition-colors"
                  title="从历史记录移除"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          );
        })}
        {recentWorkspaces.length === 0 && (
          <div className="p-3 text-center text-slate-500 text-[11px]">暂无历史工作区记录</div>
        )}
      </div>
    </div>
  </div>
);
