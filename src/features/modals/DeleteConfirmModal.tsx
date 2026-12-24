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
      icon={<Trash2 className="w-4 h-4 text-danger-fg" />}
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
            className="px-4 py-1.5 bg-surface hover:bg-hover disabled:opacity-50 text-ink-secondary border border-line rounded font-medium transition-colors"
          >
            取消
          </button>
          <button
            onClick={confirmDelete}
            disabled={isDeleting}
            className="px-4 py-1.5 bg-danger-fg hover:opacity-90 disabled:opacity-50 text-white rounded font-medium transition-opacity"
          >
            {isDeleting ? '删除中...' : '确认删除'}
          </button>
        </div>
      }
    >
      <div className="p-5 space-y-3 text-xs text-ink-secondary">
        {deleteError && (
          <div className="p-2.5 bg-danger-soft border border-danger-border rounded-lg flex items-center space-x-2 text-danger-fg text-[11px]">
            <AlertTriangle className="w-4 h-4 flex-shrink-0" />
            <span>{deleteError}</span>
          </div>
        )}
        <p className="text-ink font-medium">
          确定要将版本 <span className="font-mono text-warn-fg font-bold">{versionToDelete}</span> 移入回收站吗？
        </p>

        {downstreamChildren.length > 0 ? (
          <div className="p-3 bg-warn-soft border border-warn-border rounded-lg flex items-start space-x-2 text-warn-fg leading-relaxed font-mono text-[11px]">
            <AlertTriangle className="w-4 h-4 flex-shrink-0 mt-0.5" />
            <div>
              <span className="font-bold">拓扑继承：</span>
              检测到 {downstreamChildren.length} 个下游版本 ({downstreamChildren.join(', ')})。删除后下游版本将自动连接至祖父版本 ({grandparentParents.length > 0 ? grandparentParents.join(', ') : '根节点'})。
            </div>
          </div>
        ) : (
          <p className="text-ink-muted">
            删除后将移入回收站，可在回收站中还原。
          </p>
        )}
      </div>
    </ModalShell>
  );
};
