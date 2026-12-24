import React, { useState, useEffect, useRef } from 'react';
import { Trash2, RotateCcw, AlertTriangle, Check, RotateCw } from 'lucide-react';
import { useWorkspaceStore } from '../../store/workspaceStore';
import * as api from '../../api/client';
import { TrashItem } from '../../types';
import { ModalShell } from './ModalShell';
import { useEscapeCapture } from '../../hooks/useEscapeCapture';

export const TrashModal: React.FC = () => {
  const { isTrashModalOpen, setTrashModalOpen, loadOverview, selectVersion } =
    useWorkspaceStore();
  const [trashItems, setTrashItems] = useState<TrashItem[]>([]);
  const [isLoading, setIsLoading] = useState(false);
  const [statusMsg, setStatusMsg] = useState<{ type: 'success' | 'error'; text: string } | null>(null);
  const [confirmPurgeOpen, setConfirmPurgeOpen] = useState(false);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const requestSeqRef = useRef(0);

  const fetchTrash = async () => {
    const reqSeq = ++requestSeqRef.current;
    const epoch = useWorkspaceStore.getState().sessionEpoch;
    setIsLoading(true);
    try {
      const items = await api.listTrash();
      if (reqSeq !== requestSeqRef.current || epoch !== useWorkspaceStore.getState().sessionEpoch) return;
      setTrashItems(items);
    } catch (err: any) {
      if (reqSeq !== requestSeqRef.current || epoch !== useWorkspaceStore.getState().sessionEpoch) return;
      setStatusMsg({ type: 'error', text: `获取回收站列表失败: ${api.extractErrorMessage(err)}` });
    } finally {
      if (reqSeq === requestSeqRef.current && epoch === useWorkspaceStore.getState().sessionEpoch) {
        setIsLoading(false);
      }
    }
  };

  useEffect(() => {
    if (isTrashModalOpen) {
      setTrashItems([]);
      setStatusMsg(null);
      setConfirmPurgeOpen(false);
      setBusyAction(null);
      fetchTrash();
    }
  }, [isTrashModalOpen]);

  useEscapeCapture(confirmPurgeOpen, () => setConfirmPurgeOpen(false));
  useEscapeCapture(isTrashModalOpen && busyAction !== null && !confirmPurgeOpen, () => {});

  if (!isTrashModalOpen) return null;

  const handleRestore = async (id: string) => {
    if (busyAction) return;
    const epoch = useWorkspaceStore.getState().sessionEpoch;
    setBusyAction(`restore:${id}`);
    setStatusMsg(null);
    try {
      await api.restoreTrash(id);
      if (epoch !== useWorkspaceStore.getState().sessionEpoch) return;
      setStatusMsg({ type: 'success', text: `已还原版本: ${id}` });
      await fetchTrash();
      if (epoch !== useWorkspaceStore.getState().sessionEpoch) return;
      await loadOverview();
      if (epoch !== useWorkspaceStore.getState().sessionEpoch) return;
      await selectVersion(id);
    } catch (err: any) {
      if (epoch !== useWorkspaceStore.getState().sessionEpoch) return;
      setStatusMsg({ type: 'error', text: `还原失败: ${api.extractErrorMessage(err)}` });
    } finally {
      if (epoch === useWorkspaceStore.getState().sessionEpoch) {
        setBusyAction(null);
      }
    }
  };

  const handleConfirmPurge = async () => {
    if (busyAction) return;
    const epoch = useWorkspaceStore.getState().sessionEpoch;
    setBusyAction('purge');
    setConfirmPurgeOpen(false);
    setStatusMsg(null);
    try {
      await api.purgeTrash();
      if (epoch !== useWorkspaceStore.getState().sessionEpoch) return;
      setStatusMsg({ type: 'success', text: '已彻底清空回收站' });
      await fetchTrash();
    } catch (err: any) {
      if (epoch !== useWorkspaceStore.getState().sessionEpoch) return;
      setStatusMsg({ type: 'error', text: `清空失败: ${api.extractErrorMessage(err)}` });
    } finally {
      if (epoch === useWorkspaceStore.getState().sessionEpoch) {
        setBusyAction(null);
      }
    }
  };

  return (
    <ModalShell
      title="回收站"
      icon={<Trash2 className="w-4 h-4 text-danger-fg" />}
      headerExtra={isLoading && <RotateCw className="w-4 h-4 animate-spin text-accent mr-2" />}
      onClose={() => {
        if (!busyAction) setTrashModalOpen(false);
      }}
      footer={
        <div className="flex items-center justify-between text-xs">
          {trashItems.length > 0 ? (
            <button
              onClick={() => setConfirmPurgeOpen(true)}
              disabled={busyAction !== null}
              className="flex items-center space-x-1 text-danger-fg hover:underline disabled:opacity-50 font-medium"
            >
              <AlertTriangle className="w-3.5 h-3.5" />
              <span>清空回收站</span>
            </button>
          ) : (
            <div />
          )}

          <button
            onClick={() => {
              if (!busyAction) setTrashModalOpen(false);
            }}
            disabled={busyAction !== null}
            className="px-4 py-1.5 bg-surface hover:bg-hover disabled:opacity-50 text-ink-secondary border border-line rounded font-medium transition-colors"
          >
            关闭
          </button>
        </div>
      }
      overlay={
        confirmPurgeOpen && (
          <div className="absolute inset-0 bg-black/55 flex items-center justify-center p-6 z-50">
            <div className="w-full max-w-sm bg-surface border border-danger-border rounded-xl shadow-xl p-5 space-y-4">
              <div className="flex items-start space-x-3">
                <div className="p-2 bg-danger-soft border border-danger-border rounded-lg text-danger-fg flex-shrink-0">
                  <AlertTriangle className="w-5 h-5" />
                </div>
                <div className="space-y-1">
                  <h4 className="font-semibold text-ink text-sm">清空回收站</h4>
                  <p className="text-ink-muted text-xs leading-relaxed">
                    确定彻底清空回收站吗？此操作将永久物理删除所有暂存版本，无法撤销。
                  </p>
                </div>
              </div>
              <div className="flex items-center justify-end space-x-2 pt-2 border-t border-line">
                <button
                  type="button"
                  onClick={() => setConfirmPurgeOpen(false)}
                  className="px-3.5 py-1.5 bg-surface hover:bg-hover text-ink-secondary border border-line rounded text-xs font-medium transition-colors"
                >
                  取消
                </button>
                <button
                  type="button"
                  onClick={handleConfirmPurge}
                  disabled={busyAction !== null}
                  className="px-3.5 py-1.5 bg-danger-fg hover:opacity-90 disabled:opacity-50 text-white rounded text-xs font-medium transition-opacity"
                >
                  确认清空
                </button>
              </div>
            </div>
          </div>
        )
      }
    >
      <div className="p-4 flex-1 overflow-y-auto space-y-3 text-xs">
        {statusMsg && (
          <div
            className={`p-2.5 rounded-lg flex items-center space-x-2 border ${
              statusMsg.type === 'error'
                ? 'bg-danger-soft border-danger-border text-danger-fg'
                : 'bg-good-soft border-good-border text-good-fg'
            }`}
          >
            {statusMsg.type === 'error' ? (
              <AlertTriangle className="w-4 h-4 flex-shrink-0" />
            ) : (
              <Check className="w-4 h-4 flex-shrink-0" />
            )}
            <span>{statusMsg.text}</span>
          </div>
        )}

        {trashItems.length === 0 ? (
          <div className="p-10 text-center text-ink-muted space-y-2 select-none">
            <Trash2 className="w-8 h-8 mx-auto opacity-40 stroke-[1.2]" />
            <p className="text-xs">回收站为空</p>
          </div>
        ) : (
          <div className="space-y-2">
            {trashItems.map((item) => (
              <div
                key={item.version_id}
                className="p-3 bg-canvas border border-line rounded-lg flex items-center justify-between font-mono tabular-nums"
              >
                <div className="space-y-1">
                  <div className="flex items-center space-x-2">
                    <span className="font-semibold text-ink">{item.version_id}</span>
                    {item.original_meta?.branch && (
                      <span className="text-[10px] text-ink-secondary bg-surface border border-line px-1.5 py-0.5 rounded">
                        {item.original_meta.branch}
                      </span>
                    )}
                  </div>
                  <div className="text-[11px] text-ink-secondary font-sans truncate max-w-xs">
                    {item.original_meta?.title || '未命名版本'}
                  </div>
                  <div className="text-[10px] text-ink-muted font-mono">删除时间: {item.deleted_at}</div>
                </div>

                <button
                  onClick={() => handleRestore(item.version_id)}
                  disabled={busyAction !== null}
                  className="flex items-center space-x-1 px-3 py-1.5 bg-surface hover:bg-hover disabled:opacity-50 text-ink border border-line rounded-md transition-colors font-sans font-medium text-xs"
                >
                  <RotateCcw className="w-3.5 h-3.5 text-ink-muted" />
                  <span>{busyAction === `restore:${item.version_id}` ? '还原中...' : '还原'}</span>
                </button>
              </div>
            ))}
          </div>
        )}
      </div>
    </ModalShell>
  );
};
