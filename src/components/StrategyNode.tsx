import React, { memo } from 'react';
import { Handle, Position, NodeProps, Node } from '@xyflow/react';
import {
  Lock,
  Unlock,
  Copy,
  GitFork,
  ArrowLeftRight,
  Trash2,
  Tag,
} from 'lucide-react';
import { DagNodeData } from '../types';
import { useWorkspaceStore } from '../store/workspaceStore';
import {
  formatMetricValue,
  getNestedMetricValue,
  resolveMetricFields,
} from '../utils/diffUtils';
import { getBranchBadgeClass } from '../utils/branchColors';
import { formatVersionPath } from '../utils/versionUtils';

export const StrategyNode: React.FC<NodeProps<Node<DagNodeData>>> = memo(
  ({ data, selected }) => {
    const {
      overview,
      selectVersion,
      openDiff,
      setEvolveModalOpen,
      openDeleteModal,
      toggleLock,
      activateVersion,
    } = useWorkspaceStore();

    const { version } = data || {};
    const meta = version?.meta;
    const branch = meta?.branch || 'main';
    const tags = Array.isArray(version?.tags) ? version.tags : [];
    const isLocked = Boolean(version?.is_locked);
    const isActive = Boolean(version?.is_active);
    const metricConfig = overview?.workspace?.metric_display;
    const activeMetricFields = resolveMetricFields(version?.metrics, metricConfig);

    // 复制物理目录路径（纯前端操作，零外部进程调用）
    const handleCopyPath = async (e: React.MouseEvent) => {
      e.stopPropagation();
      if (!version?.id) return;
      const fullPath = formatVersionPath(overview?.workspace_path, meta?.name, version.id);
      try {
        if (!navigator.clipboard?.writeText) {
          throw new Error('剪贴板不可用');
        }
        await navigator.clipboard.writeText(fullPath);
      } catch (err) {
        console.error('复制路径失败:', err);
      }
    };

    // 派生该版本
    const handleEvolve = (e: React.MouseEvent) => {
      e.stopPropagation();
      if (!version?.id) return;
      selectVersion(version.id);
      setEvolveModalOpen(true);
    };

    // 与父版本比对
    const handleDiffWithParent = (e: React.MouseEvent) => {
      e.stopPropagation();
      if (!version?.id) return;
      if (meta?.parents && meta.parents.length > 0) {
        openDiff(meta.parents[0], version.id);
      } else {
        openDiff(version.id, version.id);
      }
    };

    if (!version) return null;

    return (
      <div
        className={`w-[240px] rounded-lg border transition-all duration-200 shadow-md text-slate-200 cursor-pointer overflow-hidden relative ${
          selected
            ? 'border-emerald-500 ring-1 ring-emerald-500/50 shadow-xl shadow-emerald-950/40 bg-[#121929]'
            : isActive
            ? 'border-emerald-700/80 shadow-md shadow-emerald-950/20 bg-[#111827]'
            : 'border-[#1e293b] hover:border-slate-600/80 hover:shadow-lg bg-[#111827]'
        }`}
      >
        <Handle
          type="target"
          position={Position.Left}
          className="!w-2.5 !h-2.5 !bg-emerald-400 !border-2 !border-[#0b0f19] !-left-[5px]"
        />
        <Handle
          type="source"
          position={Position.Right}
          className="!w-2.5 !h-2.5 !bg-emerald-400 !border-2 !border-[#0b0f19] !-right-[5px]"
        />

        {/* 顶部栏：版本 ID、策略名与分支 */}
        <div className="bg-[#161f30] px-2.5 py-1.5 border-b border-[#1e293b] flex items-center justify-between">
          <div className="flex items-center space-x-1.5 truncate mr-1.5">
            <span className="font-mono text-[11px] font-bold text-slate-100 shrink-0">{version.id}</span>
            {meta?.name && (
              <span className="font-mono text-[10px] text-slate-400 truncate" title={meta.name}>
                {meta.name}
              </span>
            )}
          </div>

          <div className="shrink-0">
            <span className={`text-[9px] px-1 py-0.2 rounded border font-mono font-medium ${getBranchBadgeClass(branch)}`}>
              {branch}
            </span>
          </div>
        </div>

        {/* 核心信息区 */}
        <div className="p-2.5 space-y-2">
          <div>
            <h4 className="text-[11px] font-semibold text-slate-100 truncate" title={meta?.title || version.id}>
              {meta?.title || version.id}
            </h4>
          </div>

          {/* 标签 */}
          {tags.length > 0 && (
            <div className="flex flex-wrap gap-1">
              {tags.map((t) => (
                <span key={t} className="inline-flex items-center text-[9px] bg-slate-800/90 text-amber-300 border border-amber-800/40 px-1.5 py-0.2 rounded font-mono">
                  <Tag className="w-2 h-2 mr-0.5 text-amber-400" />
                  {t}
                </span>
              ))}
            </div>
          )}

          {/* 指标展示 */}
          {version.metrics && activeMetricFields.length > 0 && (
            <div className="grid grid-cols-3 gap-1 bg-[#0b0f19] p-1.5 rounded border border-[#1e293b] font-mono text-[9px]">
              {activeMetricFields.map((f, idx) => {
                const val = getNestedMetricValue(version.metrics, f.key);
                return (
                  <div key={`${f.key}-${idx}`} className="flex flex-col items-center">
                    <span className="text-slate-500 text-[8px] uppercase tracking-wider truncate">{f.label}</span>
                    <span className="font-semibold text-slate-200 mt-0.5">
                      {formatMetricValue(val, f.format)}
                    </span>
                  </div>
                );
              })}
            </div>
          )}

          {/* 操作栏 */}
          <div className="pt-2 border-t border-[#1e293b] flex items-center justify-between text-[10px]">
            <div className="flex items-center space-x-1">
              <button
                onClick={handleCopyPath}
                className="flex items-center space-x-0.5 px-1.5 py-0.5 bg-slate-800/80 hover:bg-slate-700 text-slate-300 hover:text-white rounded border border-slate-700/60 transition-colors font-mono"
                title="复制路径"
              >
                <Copy className="w-2.5 h-2.5 text-sky-400" />
                <span>路径</span>
              </button>

              <button
                onClick={handleEvolve}
                className="flex items-center space-x-0.5 px-1.5 py-0.5 bg-slate-800/80 hover:bg-slate-700 text-slate-300 hover:text-white rounded border border-slate-700/60 transition-colors"
                title="新建版本"
              >
                <GitFork className="w-2.5 h-2.5 text-emerald-400" />
                <span>派生</span>
              </button>

              <button
                onClick={handleDiffWithParent}
                className="flex items-center space-x-0.5 px-1.5 py-0.5 bg-slate-800/80 hover:bg-slate-700 text-slate-300 hover:text-white rounded border border-slate-700/60 transition-colors"
                title="比对差异"
              >
                <ArrowLeftRight className="w-2.5 h-2.5 text-amber-400" />
                <span>比对</span>
              </button>
            </div>

            <div className="flex items-center space-x-0.5">
              {/* 锁定状态与切换 */}
              <button
                onClick={(e) => {
                  e.stopPropagation();
                  toggleLock(version.id);
                }}
                className="p-1 hover:bg-slate-800 rounded transition-colors"
                title={isLocked ? '解除锁定' : '锁定版本'}
              >
                {isLocked ? (
                  <Lock className="w-3 h-3 text-amber-400" />
                ) : (
                  <Unlock className="w-3 h-3 text-slate-500 hover:text-slate-300" />
                )}
              </button>

              {/* Active 状态与切换 */}
              <button
                onClick={(e) => {
                  e.stopPropagation();
                  if (!isActive) {
                    activateVersion(version.id);
                  }
                }}
                className="p-1 hover:bg-slate-800 rounded transition-colors"
                title={isActive ? '当前活动版本' : '设为活动版本'}
              >
                {isActive ? (
                  <span className="inline-flex items-center justify-center w-3 h-3">
                    <span className="w-2 h-2 rounded-full bg-emerald-400 animate-pulse-subtle shadow-sm shadow-emerald-400/80" />
                  </span>
                ) : (
                  <span className="inline-flex items-center justify-center w-3 h-3">
                    <span className="w-1.5 h-1.5 rounded-full border border-slate-600 hover:border-emerald-400" />
                  </span>
                )}
              </button>

              {/* 回收站 */}
              <button
                onClick={(e) => {
                  e.stopPropagation();
                  if (!isLocked) {
                    openDeleteModal(version.id);
                  }
                }}
                disabled={isLocked}
                className={`p-1 rounded transition-colors ${
                  isLocked
                    ? 'text-slate-700 cursor-not-allowed opacity-40'
                    : 'text-slate-500 hover:text-rose-400 hover:bg-slate-800'
                }`}
                title={isLocked ? '已锁定版本不可删除，请先解锁' : '移入回收站'}
              >
                <Trash2 className="w-3 h-3" />
              </button>
            </div>
          </div>
        </div>
      </div>
    );
  }
);

