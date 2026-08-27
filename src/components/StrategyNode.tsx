import React, { memo } from 'react';
import { Handle, Position, NodeProps, Node } from '@xyflow/react';
import {
  Lock,
  Unlock,
  Code2,
  GitFork,
  ArrowLeftRight,
  Trash2,
  CheckCircle2,
  Tag,
} from 'lucide-react';
import { DagNodeData } from '../types';
import { useWorkspaceStore } from '../store/workspaceStore';
import * as api from '../api/client';
import { formatMetricValue } from '../utils/diffUtils';

export const StrategyNode: React.FC<NodeProps<Node<DagNodeData>>> = memo(
  ({ data, selected }) => {
    const { version } = data;
    const {
      overview,
      selectVersion,
      openDiff,
      setEvolveModalOpen,
      openDeleteModal,
      toggleLock,
      activateVersion,
    } = useWorkspaceStore();

    const metricConfig = overview?.workspace?.metric_display;

    // 分支样式
    const getBranchColor = (branch: string) => {
      if (branch === 'main') return 'border-emerald-700/60 bg-emerald-950/40 text-emerald-300';
      if (branch.includes('rsi')) return 'border-amber-700/60 bg-amber-950/40 text-amber-300';
      if (branch.includes('atr')) return 'border-sky-700/60 bg-sky-950/40 text-sky-300';
      return 'border-purple-700/60 bg-purple-950/40 text-purple-300';
    };

    // 打开 IDE
    const handleOpenIde = async (e: React.MouseEvent) => {
      e.stopPropagation();
      try {
        await api.openSystemTarget('ide', version.id);
      } catch (err: any) {
        console.error('唤起 IDE 失败:', err);
      }
    };

    // 派生该版本
    const handleEvolve = (e: React.MouseEvent) => {
      e.stopPropagation();
      selectVersion(version.id);
      setEvolveModalOpen(true);
    };

    // 与父版本比对
    const handleDiffWithParent = (e: React.MouseEvent) => {
      e.stopPropagation();
      if (version.meta.parents.length > 0) {
        openDiff(version.meta.parents[0], version.id);
      } else {
        openDiff(version.id, version.id);
      }
    };

    return (
      <div
        onClick={() => selectVersion(version.id)}
        className={`w-[316px] rounded-lg border transition-all duration-200 shadow-lg text-slate-200 cursor-pointer overflow-hidden ${
          selected
            ? 'border-emerald-500/80 ring-1 ring-emerald-500/40 shadow-xl shadow-emerald-950/30 bg-[#121929]'
            : 'border-[#1e293b] hover:border-slate-600/80 hover:shadow-xl bg-[#111827]'
        }`}
      >
        <Handle
          type="target"
          position={Position.Left}
          className="!w-2.5 !h-2.5 !bg-emerald-400 !border-2 !border-[#0b0f19]"
        />
        <Handle
          type="source"
          position={Position.Right}
          className="!w-2.5 !h-2.5 !bg-emerald-400 !border-2 !border-[#0b0f19]"
        />

        {/* 状态与分支 */}
        <div className="bg-[#161f30] px-3.5 py-2 border-b border-[#1e293b] flex items-center justify-between">
          <div className="flex items-center space-x-2">
            <span className="font-mono text-xs font-semibold text-slate-100">{version.id}</span>
            {version.is_active && (
              <span className="inline-flex items-center space-x-1 text-[10px] text-emerald-400 bg-emerald-950/70 border border-emerald-800/80 px-1.5 py-0.5 rounded font-mono font-medium">
                <span className="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse-subtle" />
                <span>Active</span>
              </span>
            )}
          </div>

          <div className="flex items-center space-x-1.5">
            {version.is_locked ? (
              <span className="inline-flex items-center text-[10px] text-amber-300 bg-amber-950/60 border border-amber-800/60 px-1.5 py-0.5 rounded font-mono" title="已锁定 (.lock)">
                <Lock className="w-2.5 h-2.5 mr-0.5 text-amber-400" />
                锁定
              </span>
            ) : null}

            <span className={`text-[10px] px-1.5 py-0.5 rounded border font-mono font-medium ${getBranchColor(version.meta.branch)}`}>
              {version.meta.branch}
            </span>
          </div>
        </div>

        {/* 策略信息 */}
        <div className="p-3.5">
          <h4 className="text-xs font-semibold text-slate-100 truncate mb-1" title={version.meta.title}>
            {version.meta.title}
          </h4>
          <p className="text-[11px] text-slate-400 line-clamp-2 leading-relaxed h-8 mb-2.5">
            {version.meta.summary || '无描述说明'}
          </p>

          {/* 业务标签 */}
          {version.tags.length > 0 && (
            <div className="flex flex-wrap gap-1 mb-2.5">
              {version.tags.map((t) => (
                <span key={t} className="inline-flex items-center text-[10px] bg-slate-800/90 text-amber-300 border border-amber-800/40 px-1.5 py-0.5 rounded font-mono">
                  <Tag className="w-2.5 h-2.5 mr-1 text-amber-400" />
                  {t}
                </span>
              ))}
            </div>
          )}

          {/* 指标卡片 */}
          {version.metrics && metricConfig?.fields && metricConfig.fields.length > 0 && (
            <div className="grid grid-cols-3 gap-1 bg-[#0b0f19] p-1.5 rounded border border-[#1e293b] mb-2.5 font-mono text-[10px]">
              {metricConfig.fields.map((f) => {
                const val = version.metrics?.[f.key];
                return (
                  <div key={f.key} className="flex flex-col items-center py-0.5">
                    <span className="text-slate-500 text-[9px] uppercase tracking-wider truncate">{f.label}</span>
                    <span className="font-semibold text-slate-200 mt-0.5">
                      {formatMetricValue(val, f.format)}
                    </span>
                  </div>
                );
              })}
            </div>
          )}

          <div className="text-[10px] text-slate-500 font-mono mb-2.5">
            {version.meta.created_at || '-'}
          </div>

          {/* 操作栏 */}
          <div className="pt-2.5 border-t border-[#1e293b] flex items-center justify-between text-[11px]">
            <div className="flex items-center space-x-1.5">
              <button
                onClick={handleOpenIde}
                className="flex items-center space-x-1 px-2 py-1 bg-slate-800/80 hover:bg-slate-700 text-slate-300 hover:text-white rounded border border-slate-700/60 transition-colors"
                title="在外部 IDE 中打开"
              >
                <Code2 className="w-3 h-3 text-sky-400" />
                <span>IDE</span>
              </button>

              <button
                onClick={handleEvolve}
                className="flex items-center space-x-1 px-2 py-1 bg-slate-800/80 hover:bg-slate-700 text-slate-300 hover:text-white rounded border border-slate-700/60 transition-colors"
                title="基于此版本派生"
              >
                <GitFork className="w-3 h-3 text-emerald-400" />
                <span>派生</span>
              </button>

              <button
                onClick={handleDiffWithParent}
                className="flex items-center space-x-1 px-2 py-1 bg-slate-800/80 hover:bg-slate-700 text-slate-300 hover:text-white rounded border border-slate-700/60 transition-colors"
                title="与父版本比对差异"
              >
                <ArrowLeftRight className="w-3 h-3 text-amber-400" />
                <span>比对</span>
              </button>
            </div>

            <div className="flex items-center space-x-1">
              <button
                onClick={(e) => {
                  e.stopPropagation();
                  toggleLock(version.id);
                }}
                className="p-1 hover:bg-slate-800 text-slate-400 hover:text-slate-200 rounded transition-colors"
                title={version.is_locked ? '已锁定 (点击解锁)' : '未锁定 (点击锁定)'}
              >
                {version.is_locked ? (
                  <Lock className="w-3.5 h-3.5 text-amber-400" />
                ) : (
                  <Unlock className="w-3.5 h-3.5" />
                )}
              </button>

              {!version.is_active && (
                <button
                  onClick={(e) => {
                    e.stopPropagation();
                    activateVersion(version.id);
                  }}
                  className="p-1 hover:bg-slate-800 text-slate-400 hover:text-emerald-400 rounded transition-colors"
                  title="设为当前版本"
                >
                  <CheckCircle2 className="w-3.5 h-3.5" />
                </button>
              )}

              {!version.is_locked && (
                <button
                  onClick={(e) => {
                    e.stopPropagation();
                    openDeleteModal(version.id);
                  }}
                  className="p-1 hover:bg-slate-800 text-slate-400 hover:text-rose-400 rounded transition-colors"
                  title="移入回收站"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              )}
            </div>
          </div>
        </div>
      </div>
    );
  }
);

