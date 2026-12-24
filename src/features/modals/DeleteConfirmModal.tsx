import React from 'react';
import { AlertTriangle, Trash2 } from 'lucide-react';
import { useWorkspaceStore } from '../../store/workspaceStore';
import { ModalShell } from './ModalShell';

export const DeleteConfirmModal: React.FC = () => {
  const {
    isDeleteModalOpen,
    versionToDelete,
    deleteError,
    isDeleting,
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
    <ModalShell
      title="删除版本"
      icon={<Trash2 className="w-4 h-4 text-rose-400" />}
      variant="danger"
      maxWidthClass="max-w-md"
      onClose={() => {
        if (!isDeleting) closeDeleteModal();
      }}
      footer={
        <div className="flex items-center justify-end space-x-2 text-xs">
          <button
            onClick={closeDeleteModal}
            disabled={isDeleting}
            className="px-4 py-1.5 bg-slate-800 hover:bg-slate-700 disabled:opacity-50 text-slate-300 rounded font-medium transition-colors"
          >
            取消
          </button>
          <button
            onClick={confirmDelete}
            disabled={isDeleting}
            className="px-4 py-1.5 bg-rose-600 hover:bg-rose-500 disabled:opacity-50 text-white rounded font-medium transition-colors shadow-sm active:scale-[0.98]"
          >
            {isDeleting ? '删除中...' : '确认删除'}
          </button>
        </div>
      }
    >
      <div className="p-5 space-y-3 text-xs text-slate-300">
        {deleteError && (
          <div className="p-2.5 bg-rose-950/60 border border-rose-800/80 rounded-lg flex items-center space-x-2 text-rose-300 text-[11px]">
            <AlertTriangle className="w-4 h-4 flex-shrink-0" />
            <span>{deleteError}</span>
          </div>
        )}
        <p className="text-slate-100 font-medium">
          确定要将版本 <span className="font-mono text-amber-400 font-bold">{versionToDelete}</span> 移入回收站吗？
        </p>

        {downstreamChildren.length > 0 ? (
          <div className="p-3 bg-[#0b0f19] border border-amber-800/40 rounded-lg flex items-start space-x-2 text-amber-300 leading-relaxed font-mono text-[11px]">
            <AlertTriangle className="w-4 h-4 flex-shrink-0 text-amber-400 mt-0.5" />
            <div>
              <span className="font-bold">拓扑继承：</span>
              检测到 {downstreamChildren.length} 个下游版本 ({downstreamChildren.join(', ')})。删除后下游版本将自动连接至祖父版本 ({grandparentParents.length > 0 ? grandparentParents.join(', ') : '根节点'})。
            </div>
          </div>
        ) : (
          <p className="text-slate-400">
            删除后将移入回收站，可在回收站中还原。
          </p>
        )}
      </div>
    </ModalShell>
  );
};

