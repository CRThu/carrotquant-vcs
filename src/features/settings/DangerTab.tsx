import React from 'react';
import { AlertTriangle, Unlock } from 'lucide-react';

interface DangerTabProps {
  onClearAllLocks: () => void;
}

export const DangerTab: React.FC<DangerTabProps> = ({ onClearAllLocks }) => (
  <div className="space-y-4">
    <div className="border border-rose-900/60 bg-rose-950/20 rounded-xl p-4 space-y-4">
      <div className="flex items-center space-x-2 text-rose-400 font-semibold text-xs border-b border-rose-900/40 pb-2">
        <AlertTriangle className="w-4 h-4" />
        <span>危险操作区 (Danger Zone)</span>
      </div>

      <div className="flex items-center justify-between pt-1">
        <div className="space-y-0.5 max-w-[360px]">
          <div className="text-slate-200 font-medium">清除全库版本锁定</div>
          <div className="text-slate-400 text-[11px]">
            批量删除工作区内所有版本的 .lock 物理锁定文件，恢复全部版本的可写状态。
          </div>
        </div>
        <button
          type="button"
          onClick={onClearAllLocks}
          className="flex items-center space-x-1.5 px-3 py-1.5 bg-rose-950/60 hover:bg-rose-900 text-rose-300 border border-rose-800/80 rounded-lg font-medium transition-colors active:scale-[0.98] flex-shrink-0"
        >
          <Unlock className="w-3.5 h-3.5" />
          <span>清除全库锁定</span>
        </button>
      </div>
    </div>
  </div>
);
