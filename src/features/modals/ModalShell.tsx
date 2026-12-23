import React from 'react';
import { X } from 'lucide-react';

interface ModalShellProps {
  title: React.ReactNode;
  icon?: React.ReactNode;
  headerExtra?: React.ReactNode;
  footer?: React.ReactNode;
  overlay?: React.ReactNode;
  onClose: () => void;
  closeTitle?: string;
  maxWidthClass?: string;
  heightClass?: string;
  variant?: 'default' | 'danger';
  children: React.ReactNode;
}

/** 通用暗黑工业风模态框外壳（统一遮罩、标题栏、关闭按钮与常驻底部栏） */
export const ModalShell: React.FC<ModalShellProps> = ({
  title,
  icon,
  headerExtra,
  footer,
  overlay,
  onClose,
  closeTitle,
  maxWidthClass = 'max-w-lg',
  heightClass = 'max-h-[85vh]',
  variant = 'default',
  children,
}) => {
  const isDanger = variant === 'danger';
  const panelBorder = isDanger ? 'border-rose-900/60' : 'border-slate-800';
  const headerCls = isDanger
    ? 'bg-rose-950/40 border-rose-900/60 text-rose-300'
    : 'bg-[#161f30] border-[#1e293b] text-slate-100';
  const closeCls = isDanger
    ? 'text-rose-400 hover:text-rose-200 hover:bg-rose-900/40'
    : 'text-slate-400 hover:text-slate-200 hover:bg-slate-800';

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 select-none">
      <div
        className={`w-full ${maxWidthClass} ${heightClass} bg-[#111827] border ${panelBorder} rounded-xl shadow-2xl overflow-hidden flex flex-col relative`}
      >
        <div className={`h-13 px-4 border-b flex items-center justify-between flex-shrink-0 ${headerCls}`}>
          <div className="flex items-center space-x-2 font-semibold text-sm">
            {icon}
            <span>{title}</span>
          </div>
          <div className="flex items-center space-x-1">
            {headerExtra}
            <button
              type="button"
              onClick={onClose}
              title={closeTitle}
              className={`p-1 rounded transition-colors ${closeCls}`}
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {children}

        {footer && (
          <div className="p-3 bg-[#161f30] border-t border-[#1e293b] flex-shrink-0">
            {footer}
          </div>
        )}

        {overlay}
      </div>
    </div>
  );
};
