import React from 'react';
import { AlertCircle, RotateCw } from 'lucide-react';

interface ErrorBoundaryState {
  hasError: boolean;
  message: string;
}

/**
 * 顶层渲染异常兜底边界：防止局部解析/组件异常导致整页白屏且无法恢复
 */
export class ErrorBoundary extends React.Component<
  { children: React.ReactNode },
  ErrorBoundaryState
> {
  state: ErrorBoundaryState = { hasError: false, message: '' };

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return {
      hasError: true,
      message: error?.message || '界面渲染异常',
    };
  }

  componentDidCatch(error: Error, info: React.ErrorInfo): void {
    console.error('UI 渲染异常:', error, info.componentStack);
  }

  render() {
    if (!this.state.hasError) {
      return this.props.children;
    }

    return (
      <div className="h-screen w-screen flex items-center justify-center bg-[#0b0f19] text-slate-200 p-6 font-sans">
        <div className="max-w-md w-full bg-[#111827] border border-[#1e293b] rounded-xl p-6 space-y-4 shadow-2xl">
          <div className="flex items-center gap-2.5 text-rose-400">
            <AlertCircle className="w-5 h-5 shrink-0" />
            <h1 className="text-sm font-semibold">界面发生未预期错误</h1>
          </div>
          <p className="text-xs text-slate-400 break-words font-mono bg-[#0b0f19] border border-[#1e293b] rounded p-3">
            {this.state.message}
          </p>
          <button
            type="button"
            onClick={() => window.location.reload()}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-medium transition-colors"
          >
            <RotateCw className="w-3.5 h-3.5" />
            重新加载
          </button>
        </div>
      </div>
    );
  }
}
