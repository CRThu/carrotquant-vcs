import React from 'react';
import { AlertTriangle, Trash2, X } from 'lucide-react';
import { useWorkspaceStore } from '../../store/workspaceStore';

export const DeleteConfirmModal: React.FC = () => {
  const {
    isDeleteModalOpen,
    versionToDelete,
    closeDeleteModal,
    confirmDelete,
    overview,
  } = useWorkspaceStore();

  if (!isDeleteModalOpen || !versionToDelete) return null;

  // 查找下游子版本
  const downstreamChildren: string[] = [];
  if (overview?.workspace?.versions) {
    for (const [vId, meta] of Object.entries(overview.workspace.versions)) {
      if (meta.parents.includes(versionToDelete)) {
        downstreamChildren.push(vId);
      }
    }
  }

  const grandparentParents = overview?.workspace?.versions[versionToDelete]?.parents || [];

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4 select-none">
      <div className="w-full max-w-md bg-[#111827] border border-rose-900/60 rounded-xl shadow-2xl overflow-hidden flex flex-col">
        {/* 标题栏 */}
        <div className="h-12 bg-rose-950/40 border-b border-rose-900/60 px-4 flex items-center justify-between text-rose-300">
          <div className="flex items-center space-x-2 font-semibold text-sm">
            <Trash2 className="w-4 h-4 text-rose-400" />
            <span>确认移入回收站</span>
          </div>
          <button
            onClick={closeDeleteModal}
            className="p-1 text-rose-400 hover:text-rose-200 hover:bg-rose-900/40 rounded"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* 内容 */}
        <div className="p-5 space-y-3 text-xs text-slate-300">
          <p className="text-slate-100 font-medium">
            确定要将策略版本 <span className="font-mono text-amber-400 font-bold">{versionToDelete}</span> 移入安全回收站吗？
          </p>

          {downstreamChildren.length > 0 ? (
            <div className="p-3 bg-[#0b0f19] border border-amber-800/40 rounded-lg flex items-start space-x-2 text-amber-300 leading-relaxed font-mono text-[11px]">
              <AlertTriangle className="w-4 h-4 flex-shrink-0 text-amber-400 mt-0.5" />
              <div>
                <span className="font-bold">血统继承提示：</span>
                检测到该版本包含 {downstreamChildren.length} 个下游子版本 ({downstreamChildren.join(', ')})。删除后子版本将自动桥接继承其父版本 ({grandparentParents.length > 0 ? grandparentParents.join(', ') : '独立根节点'})，保持拓扑连线完整。
              </div>
            </div>
          ) : (
            <p className="text-slate-400">
              该版本将移入 <code className="font-mono text-emerald-400">.trash/</code> 回收站，同时在 <code className="font-mono text-emerald-400">.backup/</code> 生成快照归档。
            </p>
          )}
        </div>

        {/* 底部按钮 */}
        <div className="p-3 bg-[#182234] border-t border-[#1e293b] flex items-center justify-end space-x-2 text-xs">
          <button
            onClick={closeDeleteModal}
            className="px-4 py-1.5 bg-slate-800 hover:bg-slate-700 text-slate-300 rounded font-medium transition-colors"
          >
            取消
          </button>
          <button
            onClick={confirmDelete}
            className="px-4 py-1.5 bg-rose-600 hover:bg-rose-500 text-white rounded font-medium transition-colors shadow-sm"
          >
            确认删除
          </button>
        </div>
      </div>
    </div>
  );
};
