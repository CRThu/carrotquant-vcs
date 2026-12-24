import React, { useEffect, useState } from 'react';
import {
  X,
  FileCode,
  Table as TableIcon,
  Image as ImageIcon,
  FileText,
  Plus,
  Minus,
  Edit2,
  Check,
  RotateCw,
  FileType,
  ArrowRight,
} from 'lucide-react';
import { useWorkspaceStore } from '../../store/workspaceStore';
import { SourceDiffView } from './SourceDiffView';
import { TableDiffView } from './TableDiffView';
import { ImageDiffView } from './ImageDiffView';

export const DiffWindow: React.FC = () => {
  const {
    isDiffOpen,
    diffBaseId,
    diffTargetId,
    diffMode,
    diffData,
    selectedDiffFile,
    isDiffLoading,
    error,
    clearError,
    closeDiff,
    setDiffMode,
    selectDiffFile,
    openDiff,
    overview,
  } = useWorkspaceStore();

  const [showAll, setShowAll] = useState(false);
  useEffect(() => {
    if (!isDiffOpen) setShowAll(false);
  }, [isDiffOpen]);

  if (!isDiffOpen || !diffBaseId || !diffTargetId) return null;

  const allFiles = diffData?.changed_files || [];
  const changedOnlyFiles = allFiles.filter((f) => f.status !== 'unchanged');
  const unchangedCount = allFiles.length - changedOnlyFiles.length;
  const visibleFiles = showAll ? allFiles : changedOnlyFiles;
  const fileDiff = diffData?.file_diff;
  const versionsList = Object.keys(overview?.workspace?.versions || {});

  const getStatusBadge = (status: string) => {
    switch (status) {
      case 'added':
        return (
          <span className="flex items-center text-[10px] text-good-fg bg-good-soft border border-good-border px-1.5 py-0.5 rounded font-mono font-medium">
            <Plus className="w-2.5 h-2.5 mr-0.5" /> 新增
          </span>
        );
      case 'deleted':
        return (
          <span className="flex items-center text-[10px] text-danger-fg bg-danger-soft border border-danger-border px-1.5 py-0.5 rounded font-mono font-medium">
            <Minus className="w-2.5 h-2.5 mr-0.5" /> 删除
          </span>
        );
      case 'modified':
        return (
          <span className="flex items-center text-[10px] text-warn-fg bg-warn-soft border border-warn-border px-1.5 py-0.5 rounded font-mono font-medium">
            <Edit2 className="w-2.5 h-2.5 mr-0.5" /> 变更
          </span>
        );
      default:
        return (
          <span className="flex items-center text-[10px] text-ink-muted px-1.5 py-0.5 font-mono">
            <Check className="w-2.5 h-2.5 mr-0.5" /> 一致
          </span>
        );
    }
  };

  const getFileIcon = (filePath: string) => {
    if (/\.(png|jpe?g|gif|webp|bmp|svg)$/i.test(filePath)) {
      return <ImageIcon className="w-3.5 h-3.5 text-ink-muted flex-shrink-0" />;
    }
    if (/\.(html?)$/i.test(filePath)) {
      return <FileCode className="w-3.5 h-3.5 text-ink-muted flex-shrink-0" />;
    }
    if (filePath.endsWith('.py')) {
      return <FileCode className="w-3.5 h-3.5 text-ink-muted flex-shrink-0" />;
    }
    if (filePath.endsWith('.yaml') || filePath.endsWith('.yml') || filePath.endsWith('.json')) {
      return <FileType className="w-3.5 h-3.5 text-ink-muted flex-shrink-0" />;
    }
    return <FileText className="w-3.5 h-3.5 text-ink-muted flex-shrink-0" />;
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 select-none">
      <div className="w-full h-full max-w-[96vw] max-h-[94vh] bg-surface border border-line rounded-xl flex flex-col shadow-xl overflow-hidden">
        <div className="h-11 bg-subtle border-b border-line px-3 flex items-center justify-between shrink-0">
          <div className="flex items-center space-x-2.5 font-mono text-xs">
            <span className="text-ink-muted font-sans font-medium">基准:</span>
            <select
              value={diffBaseId}
              onChange={(e) => openDiff(e.target.value, diffTargetId, selectedDiffFile || undefined)}
              className="bg-surface border border-line text-ink rounded px-2.5 py-1 focus:outline-none focus:border-accent font-mono"
            >
              {versionsList.map((v) => (
                <option key={v} value={v}>
                  {v}
                </option>
              ))}
            </select>

            <ArrowRight className="w-3.5 h-3.5 text-ink-muted" />

            <span className="text-ink-muted font-sans font-medium">目标:</span>
            <select
              value={diffTargetId}
              onChange={(e) => openDiff(diffBaseId, e.target.value, selectedDiffFile || undefined)}
              className="bg-surface border border-line text-accent font-semibold rounded px-2.5 py-1 focus:outline-none focus:border-accent font-mono"
            >
              {versionsList.map((v) => (
                <option key={v} value={v}>
                  {v}
                </option>
              ))}
            </select>
          </div>

          <div className="flex items-center bg-canvas p-0.5 rounded-lg border border-line space-x-0.5">
            <button
              onClick={() => setDiffMode('source')}
              className={`flex items-center space-x-1.5 px-3 py-1 rounded-md text-xs font-medium transition-colors ${
                diffMode === 'source'
                  ? 'bg-surface text-accent shadow-sm border border-line'
                  : 'text-ink-muted hover:text-ink border border-transparent'
              }`}
            >
              <FileCode className="w-3.5 h-3.5" />
              <span>代码对比</span>
            </button>

            <button
              onClick={() => setDiffMode('table')}
              className={`flex items-center space-x-1.5 px-3 py-1 rounded-md text-xs font-medium transition-colors ${
                diffMode === 'table'
                  ? 'bg-surface text-accent shadow-sm border border-line'
                  : 'text-ink-muted hover:text-ink border border-transparent'
              }`}
            >
              <TableIcon className="w-3.5 h-3.5" />
              <span>参数配置</span>
            </button>

            <button
              onClick={() => setDiffMode('image')}
              className={`flex items-center space-x-1.5 px-3 py-1 rounded-md text-xs font-medium transition-colors ${
                diffMode === 'image'
                  ? 'bg-surface text-accent shadow-sm border border-line'
                  : 'text-ink-muted hover:text-ink border border-transparent'
              }`}
            >
              <ImageIcon className="w-3.5 h-3.5" />
              <span>图表产物</span>
            </button>
          </div>

          <div className="flex items-center space-x-1.5">
            <button
              onClick={() => openDiff(diffBaseId, diffTargetId, selectedDiffFile || undefined)}
              className="p-1.5 text-ink-muted hover:text-ink hover:bg-hover rounded transition-colors"
              title="重新比对"
            >
              <RotateCw className={`w-4 h-4 ${isDiffLoading ? 'animate-spin text-accent' : ''}`} />
            </button>
            <button
              onClick={closeDiff}
              className="p-1.5 text-ink-muted hover:text-danger-fg hover:bg-hover rounded transition-colors"
              title="关闭 (Esc)"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {error && (
          <div className="bg-danger-soft border-b border-danger-border px-4 py-1.5 flex items-center justify-between text-xs text-danger-fg">
            <span className="truncate">{error}</span>
            <button
              onClick={clearError}
              className="ml-3 hover:opacity-80 flex-shrink-0"
              aria-label="关闭错误提示"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        )}

        <div className="flex-1 flex overflow-hidden">
          <div className="w-72 bg-surface border-r border-line flex flex-col">
            <div className="px-3.5 py-2.5 bg-subtle border-b border-line-muted flex items-center justify-between gap-2 text-xs font-semibold text-ink-secondary">
              <span className="truncate tabular-nums">
                {showAll ? `全部文件 (${allFiles.length})` : `变更文件 (${changedOnlyFiles.length})`}
              </span>
              {unchangedCount > 0 && (
                <button
                  type="button"
                  onClick={() => setShowAll((prev) => !prev)}
                  className="text-[10px] font-medium text-ink-muted hover:text-accent px-1.5 py-0.5 rounded border border-line hover:border-accent-border transition-colors shrink-0 tabular-nums"
                >
                  {showAll ? '仅看变更' : `显示全部 (+${unchangedCount})`}
                </button>
              )}
            </div>

            <div className="flex-1 overflow-y-auto divide-y divide-line-muted font-mono text-xs">
              {visibleFiles.map((file) => {
                const isSelected = file.path === selectedDiffFile;
                return (
                  <button
                    key={file.path}
                    onClick={() => selectDiffFile(file.path)}
                    className={`w-full px-3.5 py-2 text-left flex items-center justify-between transition-colors ${
                      isSelected
                        ? 'bg-accent-soft text-ink border-l-2 border-accent font-medium'
                        : 'hover:bg-hover text-ink-secondary border-l-2 border-transparent'
                    }`}
                  >
                    <div className="flex items-center space-x-2 truncate">
                      {getFileIcon(file.path)}
                      <span className="truncate">{file.path}</span>
                    </div>
                    {getStatusBadge(file.status)}
                  </button>
                );
              })}

              {visibleFiles.length === 0 && (
                <div className="p-6 text-center text-ink-muted text-xs space-y-2">
                  <div>两版本文件完全一致</div>
                  {unchangedCount > 0 && (
                    <button
                      type="button"
                      onClick={() => setShowAll(true)}
                      className="text-[11px] text-accent hover:underline underline-offset-2"
                    >
                      查看全部 {unchangedCount} 个未变文件
                    </button>
                  )}
                </div>
              )}
            </div>
          </div>

          <div className="flex-1 flex flex-col bg-canvas overflow-hidden">
            {isDiffLoading ? (
              <div className="flex-1 flex items-center justify-center text-ink-muted space-x-2 font-mono">
                <RotateCw className="w-5 h-5 animate-spin text-accent" />
                <span className="text-xs">正在分析两版本差异...</span>
              </div>
            ) : selectedDiffFile && fileDiff ? (
              <>
                {diffMode === 'source' && (
                  <SourceDiffView
                    baseContent={fileDiff.base_content}
                    targetContent={fileDiff.target_content}
                    language={fileDiff.language}
                    filename={selectedDiffFile}
                    isBinary={fileDiff.is_binary}
                  />
                )}
                {diffMode === 'table' && (
                  <TableDiffView
                    baseContent={fileDiff.base_content}
                    targetContent={fileDiff.target_content}
                    filename={selectedDiffFile}
                    isBinary={fileDiff.is_binary}
                  />
                )}
                {diffMode === 'image' && (
                  <ImageDiffView
                    baseVersion={diffBaseId}
                    targetVersion={diffTargetId}
                    filePath={selectedDiffFile}
                  />
                )}
              </>
            ) : (
              <div className="flex-1 flex flex-col items-center justify-center text-ink-muted space-y-2 select-none">
                <FileCode className="w-10 h-10 opacity-40 stroke-[1.2]" />
                <p className="text-xs font-medium text-ink-secondary">请选择左侧文件查看详细差异对比</p>
                <p className="text-[11px] font-mono">支持文本代码、YAML/JSON 参数表及图表产物对比</p>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
