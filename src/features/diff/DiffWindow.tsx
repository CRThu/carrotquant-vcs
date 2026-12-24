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
          <span className="flex items-center text-[10px] text-emerald-400 bg-emerald-950/70 border border-emerald-800/70 px-1.5 py-0.5 rounded font-mono font-medium">
            <Plus className="w-2.5 h-2.5 mr-0.5" /> 新增
          </span>
        );
      case 'deleted':
        return (
          <span className="flex items-center text-[10px] text-rose-400 bg-rose-950/70 border border-rose-800/70 px-1.5 py-0.5 rounded font-mono font-medium">
            <Minus className="w-2.5 h-2.5 mr-0.5" /> 删除
          </span>
        );
      case 'modified':
        return (
          <span className="flex items-center text-[10px] text-amber-400 bg-amber-950/70 border border-amber-800/70 px-1.5 py-0.5 rounded font-mono font-medium">
            <Edit2 className="w-2.5 h-2.5 mr-0.5" /> 变更
          </span>
        );
      default:
        return (
          <span className="flex items-center text-[10px] text-slate-500 px-1.5 py-0.5 font-mono">
            <Check className="w-2.5 h-2.5 mr-0.5" /> 一致
          </span>
        );
    }
  };

  const getFileIcon = (filePath: string) => {
    if (/\.(png|jpe?g|gif|webp|bmp|svg)$/i.test(filePath)) {
      return <ImageIcon className="w-3.5 h-3.5 text-amber-400 flex-shrink-0" />;
    }
    if (/\.(html?)$/i.test(filePath)) {
      return <FileCode className="w-3.5 h-3.5 text-amber-400 flex-shrink-0" />;
    }
    if (filePath.endsWith('.py')) {
      return <FileCode className="w-3.5 h-3.5 text-sky-400 flex-shrink-0" />;
    }
    if (filePath.endsWith('.yaml') || filePath.endsWith('.yml') || filePath.endsWith('.json')) {
      return <FileType className="w-3.5 h-3.5 text-emerald-400 flex-shrink-0" />;
    }
    return <FileText className="w-3.5 h-3.5 text-slate-400 flex-shrink-0" />;
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 select-none">
      <div className="w-full h-full max-w-[96vw] max-h-[94vh] bg-[#111827] border border-slate-800 rounded-xl flex flex-col shadow-2xl overflow-hidden">
        {/* 顶栏：版本选择与模式切换 */}
        <div className="h-13 bg-[#161f30] border-b border-[#1e293b] px-4 flex items-center justify-between">
          {/* 版本选择器 */}
          <div className="flex items-center space-x-2.5 font-mono text-xs">
            <span className="text-slate-400 font-sans font-medium">基准:</span>
            <select
              value={diffBaseId}
              onChange={(e) => openDiff(e.target.value, diffTargetId, selectedDiffFile || undefined)}
              className="bg-[#0b0f19] border border-slate-700/80 text-slate-200 rounded px-2.5 py-1 focus:outline-none focus:border-emerald-500 font-mono"
            >
              {versionsList.map((v) => (
                <option key={v} value={v}>
                  {v}
                </option>
              ))}
            </select>

            <ArrowRight className="w-3.5 h-3.5 text-slate-500" />

            <span className="text-slate-400 font-sans font-medium">目标:</span>
            <select
              value={diffTargetId}
              onChange={(e) => openDiff(diffBaseId, e.target.value, selectedDiffFile || undefined)}
              className="bg-[#0b0f19] border border-slate-700/80 text-emerald-300 font-semibold rounded px-2.5 py-1 focus:outline-none focus:border-emerald-500 font-mono"
            >
              {versionsList.map((v) => (
                <option key={v} value={v}>
                  {v}
                </option>
              ))}
            </select>
          </div>

          {/* 三大比对模式分段控制器 */}
          <div className="flex items-center bg-[#0b0f19] p-1 rounded-lg border border-slate-800 space-x-1">
            <button
              onClick={() => setDiffMode('source')}
              className={`flex items-center space-x-1.5 px-3 py-1.5 rounded-md text-xs font-medium transition-all ${
                diffMode === 'source'
                  ? 'bg-slate-800 text-emerald-300 shadow-sm border border-slate-700/60'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              <FileCode className="w-3.5 h-3.5 text-sky-400" />
              <span>代码对比</span>
            </button>

            <button
              onClick={() => setDiffMode('table')}
              className={`flex items-center space-x-1.5 px-3 py-1.5 rounded-md text-xs font-medium transition-all ${
                diffMode === 'table'
                  ? 'bg-slate-800 text-emerald-300 shadow-sm border border-slate-700/60'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              <TableIcon className="w-3.5 h-3.5 text-emerald-400" />
              <span>参数配置</span>
            </button>

            <button
              onClick={() => setDiffMode('image')}
              className={`flex items-center space-x-1.5 px-3 py-1.5 rounded-md text-xs font-medium transition-all ${
                diffMode === 'image'
                  ? 'bg-slate-800 text-emerald-300 shadow-sm border border-slate-700/60'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              <ImageIcon className="w-3.5 h-3.5 text-amber-400" />
              <span>图表产物</span>
            </button>
          </div>

          {/* 刷新与关闭 */}
          <div className="flex items-center space-x-1.5">
            <button
              onClick={() => openDiff(diffBaseId, diffTargetId, selectedDiffFile || undefined)}
              className="p-1.5 text-slate-400 hover:text-slate-200 hover:bg-slate-800 rounded transition-colors"
              title="重新比对"
            >
              <RotateCw className={`w-4 h-4 ${isDiffLoading ? 'animate-spin text-emerald-400' : ''}`} />
            </button>
            <button
              onClick={closeDiff}
              className="p-1.5 text-slate-400 hover:text-rose-400 hover:bg-slate-800 rounded transition-colors"
              title="关闭 (Esc)"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {/* 内置错误提示条（防止被全屏 z-50 遮罩盖住） */}
        {error && (
          <div className="bg-rose-950/90 border-b border-rose-800/80 px-4 py-1.5 flex items-center justify-between text-xs text-rose-200">
            <span className="truncate">{error}</span>
            <button
              onClick={clearError}
              className="ml-3 text-rose-300 hover:text-white flex-shrink-0"
              aria-label="关闭错误提示"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        )}

        {/* 视窗主体 */}
        <div className="flex-1 flex overflow-hidden">
          {/* 变更文件列表（默认仅显示差异文件，与 CLI 语义一致） */}
          <div className="w-72 bg-[#111827] border-r border-[#1e293b] flex flex-col">
            <div className="px-3.5 py-2.5 bg-[#161f30] border-b border-[#1e293b] flex items-center justify-between gap-2 text-xs font-semibold text-slate-300">
              <span className="truncate">
                {showAll ? `全部文件 (${allFiles.length})` : `变更文件 (${changedOnlyFiles.length})`}
              </span>
              {unchangedCount > 0 && (
                <button
                  type="button"
                  onClick={() => setShowAll((prev) => !prev)}
                  className="text-[10px] font-medium text-slate-400 hover:text-emerald-300 px-1.5 py-0.5 rounded border border-slate-700/70 hover:border-emerald-700/70 transition-colors shrink-0"
                >
                  {showAll ? '仅看变更' : `显示全部 (+${unchangedCount})`}
                </button>
              )}
            </div>

            <div className="flex-1 overflow-y-auto divide-y divide-slate-800/40 font-mono text-xs">
              {visibleFiles.map((file) => {
                const isSelected = file.path === selectedDiffFile;
                return (
                  <button
                    key={file.path}
                    onClick={() => selectDiffFile(file.path)}
                    className={`w-full px-3.5 py-2 text-left flex items-center justify-between transition-colors ${
                      isSelected
                        ? 'bg-[#182234] text-white border-l-2 border-emerald-400 font-medium'
                        : 'hover:bg-slate-800/50 text-slate-300'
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
                <div className="p-6 text-center text-slate-500 text-xs space-y-2">
                  <div>两版本文件完全一致</div>
                  {unchangedCount > 0 && (
                    <button
                      type="button"
                      onClick={() => setShowAll(true)}
                      className="text-[11px] text-emerald-400 hover:text-emerald-300 underline underline-offset-2"
                    >
                      查看全部 {unchangedCount} 个未变文件
                    </button>
                  )}
                </div>
              )}
            </div>
          </div>

          {/* 比对内容渲染 */}
          <div className="flex-1 flex flex-col bg-[#0b0f19] overflow-hidden">
            {isDiffLoading ? (
              <div className="flex-1 flex items-center justify-center text-slate-400 space-x-2 font-mono">
                <RotateCw className="w-5 h-5 animate-spin text-emerald-400" />
                <span className="text-xs">正在分析两版本差异...</span>
              </div>
            ) : selectedDiffFile && fileDiff ? (
              <>
                {diffMode === 'source' && (
                  <SourceDiffView
                    baseContent={fileDiff.base_content}
                    targetContent={fileDiff.target_content}
                    language={fileDiff.language}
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
              <div className="flex-1 flex flex-col items-center justify-center text-slate-500 space-y-2 select-none">
                <FileCode className="w-10 h-10 text-slate-600 stroke-[1.2]" />
                <p className="text-xs font-medium text-slate-400">请选择左侧文件查看详细差异对比</p>
                <p className="text-[11px] text-slate-600 font-mono">支持文本代码、YAML/JSON 参数表及图表产物对比</p>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};

