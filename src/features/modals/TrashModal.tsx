import React, { useState, useEffect } from 'react';
import { X, Trash2, RotateCcw, AlertTriangle, Check, RotateCw } from 'lucide-react';
import { useWorkspaceStore } from '../../store/workspaceStore';
import * as api from '../../api/client';
import { TrashItem } from '../../types';

export const TrashModal: React.FC = () => {
  const { isTrashModalOpen, setTrashModalOpen, loadOverview, selectVersion } = useWorkspaceStore();
  const [trashItems, setTrashItems] = useState<TrashItem[]>([]);
  const [isLoading, setIsLoading] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  const fetchTrash = async () => {
    setIsLoading(true);
    try {
      const items = await api.listTrash();
      setTrashItems(items);
    } catch (err: any) {
      console.error('获取回收站列表失败:', err);
    } finally {
      setIsLoading(false);
    }
  };

  useEffect(() => {
    if (isTrashModalOpen) {
      setStatusMsg(null);
      fetchTrash();
    }
  }, [isTrashModalOpen]);

  if (!isTrashModalOpen) return null;

  const handleRestore = async (id: string) => {
    try {
      await api.restoreTrash(id);
      setStatusMsg(`已还原策略版本: ${id}`);
      await fetchTrash();
      await loadOverview();
      await selectVersion(id);
    } catch (err: any) {
      alert(`还原失败: ${api.extractErrorMessage(err)}`);
    }
  };

  const handlePurge = async () => {
    if (!confirm('确定彻底清空回收站吗？此操作将永久物理删除所有暂存策略！')) return;
    try {
      await api.purgeTrash();
      setStatusMsg('已彻底清空回收站');
      await fetchTrash();
    } catch (err: any) {
      alert(`清空失败: ${api.extractErrorMessage(err)}`);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 select-none">
      <div className="w-full max-w-lg bg-[#111827] border border-slate-800 rounded-xl shadow-2xl overflow-hidden flex flex-col max-h-[85vh]">
        {/* 标题栏 */}
        <div className="h-13 bg-[#161f30] border-b border-[#1e293b] px-4 flex items-center justify-between">
          <div className="flex items-center space-x-2 text-slate-100 font-semibold text-sm">
            <Trash2 className="w-4 h-4 text-rose-400" />
            <span>回收站</span>
          </div>
          <div className="flex items-center space-x-1">
            {isLoading && <RotateCw className="w-4 h-4 animate-spin text-emerald-400 mr-2" />}
            <button
              onClick={() => setTrashModalOpen(false)}
              className="p-1 text-slate-400 hover:text-slate-200 hover:bg-slate-800 rounded transition-colors"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {/* 主体列表 */}
        <div className="p-4 flex-1 overflow-y-auto space-y-3 text-xs">
          {statusMsg && (
            <div className="p-2.5 bg-emerald-950/60 border border-emerald-800/80 rounded-lg flex items-center space-x-2 text-emerald-300">
              <Check className="w-4 h-4 flex-shrink-0" />
              <span>{statusMsg}</span>
            </div>
          )}

          {trashItems.length === 0 ? (
            <div className="p-10 text-center text-slate-500 space-y-2 select-none">
              <Trash2 className="w-8 h-8 mx-auto text-slate-600 stroke-[1.2]" />
              <p className="text-xs">回收站暂无任何已删除的版本</p>
            </div>
          ) : (
            <div className="space-y-2">
              {trashItems.map((item) => (
                <div
                  key={item.version_id}
                  className="p-3 bg-[#0b0f19] border border-slate-800 rounded-lg flex items-center justify-between font-mono"
                >
                  <div className="space-y-1">
                    <div className="flex items-center space-x-2">
                      <span className="font-semibold text-slate-200">{item.version_id}</span>
                      {item.original_meta?.branch && (
                        <span className="text-[10px] text-slate-400 bg-slate-800/80 border border-slate-700/60 px-1.5 py-0.5 rounded">
                          {item.original_meta.branch}
                        </span>
                      )}
                    </div>
                    <div className="text-[11px] text-slate-400 font-sans truncate max-w-xs">
                      {item.original_meta?.title || '未命名策略'}
                    </div>
                    <div className="text-[10px] text-slate-500 font-mono">删除时间: {item.deleted_at}</div>
                  </div>

                  <button
                    onClick={() => handleRestore(item.version_id)}
                    className="flex items-center space-x-1 px-3 py-1.5 bg-[#182234] hover:bg-slate-700 text-slate-200 hover:text-white border border-slate-700/60 rounded-md transition-colors font-sans font-medium text-xs active:scale-[0.98]"
                  >
                    <RotateCcw className="w-3.5 h-3.5 text-emerald-400" />
                    <span>还原</span>
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>

        {/* 底部按钮 */}
        <div className="p-3 bg-[#161f30] border-t border-[#1e293b] flex items-center justify-between text-xs">
          {trashItems.length > 0 ? (
            <button
              onClick={handlePurge}
              className="flex items-center space-x-1 text-rose-400 hover:text-rose-300 font-medium transition-colors"
            >
              <AlertTriangle className="w-3.5 h-3.5" />
              <span>彻底清空</span>
            </button>
          ) : (
            <div />
          )}

          <button
            onClick={() => setTrashModalOpen(false)}
            className="px-4 py-1.5 bg-slate-800 hover:bg-slate-700 text-slate-300 rounded font-medium transition-colors"
          >
            关闭
          </button>
        </div>
      </div>
    </div>
  );
};

