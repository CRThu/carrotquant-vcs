import React, { useState } from 'react';
import { FolderPlus, FolderOpen, History, ArrowRight } from 'lucide-react';
import { useWorkspaceStore } from '../store/workspaceStore';

export const EmptyState: React.FC = () => {
  const { overview, openWorkspace, setSettingsModalOpen } = useWorkspaceStore();
  const [inputPath, setInputPath] = useState('');

  const handleOpen = (path: string) => {
    if (path.trim()) {
      openWorkspace(path.trim());
    }
  };

  return (
    <div className="flex-1 h-full flex flex-col items-center justify-center p-6 bg-dot-grid select-none">
      <div className="max-w-md w-full bg-[#111827] border border-[#1e293b] rounded-xl p-8 shadow-2xl space-y-6">
        <div className="text-center space-y-2">
          <div className="w-12 h-12 rounded-xl bg-emerald-950/60 border border-emerald-800/80 flex items-center justify-center mx-auto text-emerald-400">
            <FolderPlus className="w-6 h-6" />
          </div>
          <h2 className="text-lg font-bold text-slate-100">打开量化策略工作区</h2>
          <p className="text-xs text-slate-400 leading-relaxed">
            选择包含 index.yaml 与 strategies/ 目录的物理工作区
          </p>
        </div>

        {/* 工作区路径输入 */}
        <div className="space-y-2">
          <label className="text-xs font-semibold text-slate-300">本地工作区绝对路径</label>
          <div className="flex space-x-2">
            <input
              type="text"
              value={inputPath}
              onChange={(e) => setInputPath(e.target.value)}
              placeholder="例如 D:/Quant_CTA_Strategies"
              className="flex-1 bg-[#0b0f19] border border-[#1e293b] rounded-lg px-3 py-2 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
              onKeyDown={(e) => e.key === 'Enter' && handleOpen(inputPath)}
            />
            <button
              onClick={() => handleOpen(inputPath)}
              disabled={!inputPath.trim()}
              className="px-4 py-2 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white rounded-lg text-xs font-medium flex items-center space-x-1 transition-colors"
            >
              <span>打开</span>
              <ArrowRight className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        {/* 历史工作区 */}
        {overview?.recent_workspaces && overview.recent_workspaces.length > 0 && (
          <div className="space-y-2 pt-2 border-t border-[#1e293b]">
            <div className="flex items-center space-x-1.5 text-xs text-slate-400">
              <History className="w-3.5 h-3.5" />
              <span>最近打开的工作区</span>
            </div>
            <div className="space-y-1 max-h-40 overflow-y-auto font-mono text-xs">
              {overview.recent_workspaces.map((p) => (
                <button
                  key={p}
                  onClick={() => handleOpen(p)}
                  className="w-full text-left px-3 py-2 bg-[#0b0f19] hover:bg-slate-800/80 border border-[#1e293b] rounded-lg truncate text-slate-300 hover:text-white transition-colors flex items-center justify-between group"
                >
                  <span className="truncate">{p}</span>
                  <FolderOpen className="w-3.5 h-3.5 text-slate-500 group-hover:text-emerald-400 ml-2 flex-shrink-0" />
                </button>
              ))}
            </div>
          </div>
        )}

        <div className="pt-2 text-center">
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
