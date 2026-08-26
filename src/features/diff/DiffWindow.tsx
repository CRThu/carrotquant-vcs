import React from 'react';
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
    closeDiff,
    setDiffMode,
    selectDiffFile,
    openDiff,
    overview,
  } = useWorkspaceStore();

  if (!isDiffOpen || !diffBaseId || !diffTargetId) return null;

  const changedFiles = diffData?.changed_files || [];
  const fileDiff = diffData?.file_diff;
  const versionsList = Object.keys(overview?.workspace?.versions || {});

  const getStatusBadge = (status: string) => {
    switch (status) {
      case 'added':
        return (
          <span className="flex items-center text-[10px] text-emerald-400 bg-emerald-950/80 px-1.5 py-0.5 rounded font-mono">
            <Plus className="w-2.5 h-2.5 mr-0.5" /> 新增
          </span>
        );
      case 'deleted':
        return (
          <span className="flex items-center text-[10px] text-rose-400 bg-rose-950/80 px-1.5 py-0.5 rounded font-mono">
            <Minus className="w-2.5 h-2.5 mr-0.5" /> 删除
          </span>
        );
      case 'modified':
        return (
          <span className="flex items-center text-[10px] text-amber-400 bg-amber-950/80 px-1.5 py-0.5 rounded font-mono">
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

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4 select-none">
      <div className="w-full h-full max-w-[96vw] max-h-[94vh] bg-[#111827] border border-[#1e293b] rounded-xl flex flex-col shadow-2xl overflow-hidden">
        {/* 顶栏：版本选择与模式切换 */}
        <div className="h-14 bg-[#182234] border-b border-[#1e293b] px-4 flex items-center justify-between">
          {/* 版本选择器 */}
          <div className="flex items-center space-x-2 font-mono text-xs">
            <span className="text-slate-400">基准 (Base):</span>
            <select
              value={diffBaseId}
              onChange={(e) => openDiff(e.target.value, diffTargetId, selectedDiffFile || undefined)}
              className="bg-[#0b0f19] border border-slate-700 text-slate-200 rounded px-2.5 py-1 focus:outline-none focus:border-emerald-500"
            >
              {versionsList.map((v) => (
                <option key={v} value={v}>
                  {v}
                </option>
              ))}
            </select>

            <span className="text-slate-500">➔</span>

            <span className="text-slate-400">目标 (Target):</span>
            <select
              value={diffTargetId}
              onChange={(e) => openDiff(diffBaseId, e.target.value, selectedDiffFile || undefined)}
              className="bg-[#0b0f19] border border-slate-700 text-emerald-300 font-bold rounded px-2.5 py-1 focus:outline-none focus:border-emerald-500"
            >
              {versionsList.map((v) => (
                <option key={v} value={v}>
                  {v}
                </option>
              ))}
            </select>
          </div>

          {/* 三大比对模式切换 */}
          <div className="flex items-center bg-[#0b0f19] p-1 rounded-lg border border-[#1e293b] space-x-1">
            <button
              onClick={() => setDiffMode('source')}
              className={`flex items-center space-x-1.5 px-3 py-1.5 rounded-md text-xs font-medium transition-colors ${
                diffMode === 'source'
                  ? 'bg-emerald-600 text-white shadow'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              <FileCode className="w-3.5 h-3.5" />
              <span>代码对比</span>
            </button>

            <button
              onClick={() => setDiffMode('table')}
              className={`flex items-center space-x-1.5 px-3 py-1.5 rounded-md text-xs font-medium transition-colors ${
                diffMode === 'table'
                  ? 'bg-emerald-600 text-white shadow'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              <TableIcon className="w-3.5 h-3.5" />
              <span>配置/参数对比</span>
            </button>

            <button
              onClick={() => setDiffMode('image')}
              className={`flex items-center space-x-1.5 px-3 py-1.5 rounded-md text-xs font-medium transition-colors ${
                diffMode === 'image'
                  ? 'bg-emerald-600 text-white shadow'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              <ImageIcon className="w-3.5 h-3.5" />
              <span>产物图表对比</span>
            </button>
          </div>

          {/* 刷新与关闭 */}
          <div className="flex items-center space-x-2">
            <button
              onClick={() => openDiff(diffBaseId, diffTargetId, selectedDiffFile || undefined)}
              className="p-1.5 text-slate-400 hover:text-slate-200 hover:bg-slate-700/60 rounded"
              title="重新比对"
            >
              <RotateCw className={`w-4 h-4 ${isDiffLoading ? 'animate-spin text-emerald-400' : ''}`} />
            </button>
            <button
              onClick={closeDiff}
              className="p-1.5 text-slate-400 hover:text-rose-400 hover:bg-slate-700/60 rounded"
              title="关闭 (Esc)"
            >
              <X className="w-5 h-5" />
            </button>
          </div>
        </div>

        {/* 视窗主体 */}
        <div className="flex-1 flex overflow-hidden">
          {/* 变动文件列表 */}
          <div className="w-72 bg-[#111827] border-r border-[#1e293b] flex flex-col">
            <div className="px-3 py-2 bg-[#182234] border-b border-[#1e293b] flex items-center justify-between text-xs font-semibold text-slate-300">
              <span>变动文件 ({changedFiles.length})</span>
            </div>

            <div className="flex-1 overflow-y-auto divide-y divide-slate-800/40 font-mono text-xs">
              {changedFiles.map((file) => {
                const isSelected = file.path === selectedDiffFile;
                return (
                  <button
                    key={file.path}
                    onClick={() => selectDiffFile(file.path)}
                    className={`w-full px-3 py-2 text-left flex items-center justify-between transition-colors ${
                      isSelected
                        ? 'bg-slate-800 text-emerald-300 font-semibold'
                        : 'hover:bg-slate-800/50 text-slate-300'
                    }`}
                  >
                    <div className="flex items-center space-x-1.5 truncate">
                      <FileText className="w-3.5 h-3.5 text-slate-400 flex-shrink-0" />
                      <span className="truncate">{file.path}</span>
                    </div>
                    {getStatusBadge(file.status)}
                  </button>
                );
              })}

              {changedFiles.length === 0 && (
                <div className="p-4 text-center text-slate-500 text-xs">两版本无差异文件</div>
              )}
            </div>
          </div>

          {/* 比对内容渲染 */}
          <div className="flex-1 flex flex-col bg-[#0b0f19] overflow-hidden">
            {isDiffLoading ? (
              <div className="flex-1 flex items-center justify-center text-slate-400 space-x-2">
                <RotateCw className="w-5 h-5 animate-spin text-emerald-400" />
                <span className="text-xs">正在分析差异...</span>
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
              <div className="flex-1 flex items-center justify-center text-slate-500 text-xs">
                选择左侧文件查看差异
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
