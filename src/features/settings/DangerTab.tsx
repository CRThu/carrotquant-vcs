import React from 'react';
import { AlertTriangle, Unlock } from 'lucide-react';

interface DangerTabProps {
  onClearAllLocks: () => void;
}

export const DangerTab: React.FC<DangerTabProps> = ({ onClearAllLocks }) => (
  <div className="space-y-4">
    <div className="border border-danger-border bg-danger-soft/40 rounded-xl p-4 space-y-4">
      <div className="flex items-center space-x-2 text-danger-fg font-semibold text-xs border-b border-danger-border pb-2">
        <AlertTriangle className="w-4 h-4" />
        <span>危险操作区 (Danger Zone)</span>
      </div>

      <div className="flex items-center justify-between pt-1 gap-4">
        <div className="space-y-0.5 max-w-[360px]">
          <div className="text-ink font-medium">清除全库版本锁定</div>
          <div className="text-ink-muted text-[11px]">
            批量删除工作区内所有版本的 .lock 锁定文件（软锁），恢复全部版本在 VCS 内的可编辑状态。
          </div>
        </div>
        <button
          type="button"
          onClick={onClearAllLocks}
          className="flex items-center space-x-1.5 px-3 py-1.5 bg-danger-soft hover:bg-danger-fg hover:text-white text-danger-fg border border-danger-border rounded-lg font-medium transition-colors flex-shrink-0"
        >
          <Unlock className="w-3.5 h-3.5" />
          <span>清除全库锁定</span>
        </button>
      </div>
    </div>
  </div>
);
