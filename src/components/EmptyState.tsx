import React, { useState } from 'react';
import { Folder, FolderOpen, History, ArrowRight, Loader2 } from 'lucide-react';
import { useWorkspaceStore } from '../store/workspaceStore';
import { pickDirectory } from '../api/client';

export const EmptyState: React.FC = () => {
  const { overview, openWorkspace, setSettingsModalOpen } = useWorkspaceStore();
  const [inputPath, setInputPath] = useState('');
  const [isPicking, setIsPicking] = useState(false);

  const handleOpen = (path: string) => {
    if (path.trim()) {
      openWorkspace(path.trim());
    }
  };

  const handleBrowse = async () => {
    try {
      setIsPicking(true);
      const selected = await pickDirectory();
      if (selected) {
        setInputPath(selected);
      }
    } catch {
      // 容错处理
    } finally {
      setIsPicking(false);
    }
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
            <h2 className="text-base font-semibold text-slate-100 tracking-tight">打开策略工作区</h2>
            <p className="text-xs text-slate-400 font-mono mt-0.5">
              选择或输入包含策略目录与 index.yaml 的物理路径
            </p>
          </div>
        </div>

        {/* 路径输入与浏览/打开组合控件 */}
        <div className="space-y-2">
          <div className="flex space-x-2">
            <input
              type="text"
              value={inputPath}
              onChange={(e) => setInputPath(e.target.value)}
              placeholder="输入工作区物理路径，如 D:/Quant_Strategies"
              className="flex-1 bg-[#0b0f19] border border-slate-800 rounded-lg px-3 py-2 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500/70 focus:ring-1 focus:ring-emerald-500/30 transition-all placeholder:text-slate-600"
              onKeyDown={(e) => e.key === 'Enter' && handleOpen(inputPath)}
            />
            <button
              onClick={handleBrowse}
              disabled={isPicking}
              className="px-3 py-2 bg-[#182234] hover:bg-slate-700 text-slate-200 hover:text-white rounded-lg text-xs font-medium flex items-center space-x-1.5 border border-slate-700/60 transition-colors flex-shrink-0 active:scale-[0.98]"
              title="浏览本地目录选择文件夹"
            >
              {isPicking ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin text-emerald-400" />
              ) : (
                <FolderOpen className="w-3.5 h-3.5 text-slate-400" />
              )}
              <span>浏览...</span>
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

        {/* 最近工作区列表 */}
        {overview?.recent_workspaces && overview.recent_workspaces.length > 0 && (
          <div className="space-y-2 pt-3 border-t border-[#1e293b]">
            <div className="flex items-center space-x-1.5 text-xs text-slate-400 font-medium">
              <History className="w-3.5 h-3.5 text-slate-500" />
              <span>最近工作区</span>
            </div>
            <div className="space-y-1.5 max-h-48 overflow-y-auto font-mono text-xs pr-1">
              {overview.recent_workspaces.map((p) => (
                <button
                  key={p}
                  onClick={() => handleOpen(p)}
                  className="w-full text-left px-3 py-2 bg-[#0b0f19] hover:bg-slate-800/80 border border-slate-800/80 hover:border-slate-700 rounded-lg truncate text-slate-300 hover:text-white transition-colors flex items-center justify-between group"
                >
                  <span className="truncate">{p}</span>
                  <FolderOpen className="w-3.5 h-3.5 text-slate-500 group-hover:text-emerald-400 ml-2 flex-shrink-0 transition-colors" />
                </button>
              ))}
            </div>
          </div>
        )}

        {/* 底部偏好设置 */}
        <div className="pt-1 text-center">
          <button
            onClick={() => setSettingsModalOpen(true)}
            className="text-xs text-slate-500 hover:text-slate-300 transition-colors"
          >
            偏好设置
          </button>
        </div>
      </div>
    </div>
  );
};

