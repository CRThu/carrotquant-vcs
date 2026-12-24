import { useEffect } from 'react';

/** 在捕获阶段拦截 Escape，优先关闭内层弹窗或确认框而不穿透触发外层监听 */
export function useEscapeCapture(active: boolean, onClose: () => void) {
  useEffect(() => {
    if (!active) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  }, [active, onClose]);
}
