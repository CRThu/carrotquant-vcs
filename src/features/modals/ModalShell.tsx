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

/** 通用模态框外壳（统一遮罩、标题栏、关闭按钮与常驻底部栏，自适应浅/深主题） */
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
  const panelBorder = isDanger ? 'border-danger-border' : 'border-line';
  const headerCls = isDanger
    ? 'bg-danger-soft border-danger-border text-danger-fg'
    : 'bg-subtle border-line text-ink';
  const closeCls = isDanger
    ? 'text-danger-fg hover:bg-black/10 dark:hover:bg-white/10'
    : 'text-ink-muted hover:text-ink hover:bg-hover';

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 select-none">
      <div
        className={`w-full ${maxWidthClass} ${heightClass} bg-surface border ${panelBorder} rounded-xl shadow-xl overflow-hidden flex flex-col relative`}
      >
        <div className={`h-11 px-3 border-b flex items-center justify-between flex-shrink-0 ${headerCls}`}>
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
          <div className="p-3 bg-subtle border-t border-line flex-shrink-0">
            {footer}
          </div>
        )}

        {overlay}
      </div>
    </div>
  );
};
