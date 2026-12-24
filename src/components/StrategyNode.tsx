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
import { getBranchBadgeClass, getBranchHexColor } from '../utils/branchColors';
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
    const branchColor = getBranchHexColor(branch);
    const tags = Array.isArray(version?.tags) ? version.tags : [];
    const isLocked = Boolean(version?.is_locked);
    const isActive = Boolean(version?.is_active);
    const metricConfig = overview?.workspace?.metric_display;
    const activeMetricFields = resolveMetricFields(version?.metrics, metricConfig);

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

    const handleEvolve = (e: React.MouseEvent) => {
      e.stopPropagation();
      if (!version?.id) return;
      selectVersion(version.id);
      setEvolveModalOpen(true);
    };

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
        className={`w-[228px] rounded-lg border transition-colors bg-surface text-ink cursor-pointer overflow-hidden relative ${
          selected
            ? 'border-accent ring-1 ring-accent-border shadow-sm'
            : 'border-line hover:border-ink-muted shadow-[0_1px_2px_rgba(0,0,0,0.06)]'
        }`}
      >
        <Handle
          type="target"
          position={Position.Left}
          className="!w-2 !h-2 !-left-[4px]"
        />
        <Handle
          type="source"
          position={Position.Right}
          className="!w-2 !h-2 !-right-[4px]"
        />

        {/* 顶部栏：版本 ID、目录名与中性圆点分支标签 */}
        <div className="bg-subtle px-2 py-1 border-b border-line-muted flex items-center justify-between gap-1.5">
          <div className="flex items-center space-x-1.5 truncate min-w-0">
            <span className="font-mono text-[11px] font-bold text-ink tabular-nums shrink-0">{version.id}</span>
            {meta?.name && (
              <span className="font-mono text-[10px] text-ink-muted truncate" title={meta.name}>
                {meta.name}
              </span>
            )}
          </div>

          <span
            className={`inline-flex items-center gap-1 shrink-0 text-[10px] px-1.5 py-0.5 rounded border font-mono ${getBranchBadgeClass(branch)}`}
          >
            <span
              className="w-1.5 h-1.5 rounded-full shrink-0"
              style={{ backgroundColor: branchColor }}
            />
            <span className="max-w-[78px] truncate">{branch}</span>
          </span>
        </div>

        {/* 核心信息区 */}
        <div className="p-2 space-y-1.5">
          <h4 className="text-[11px] font-semibold text-ink truncate" title={meta?.title || version.id}>
            {meta?.title || version.id}
          </h4>

          {tags.length > 0 && (
            <div className="flex flex-wrap gap-1">
              {tags.map((t) => (
                <span
                  key={t}
                  className="inline-flex items-center text-[9px] bg-subtle text-ink-secondary border border-line px-1.5 py-0.5 rounded font-mono"
                >
                  <Tag className="w-2.5 h-2.5 mr-0.5 text-ink-muted" />
                  {t}
                </span>
              ))}
            </div>
          )}

          {version.metrics && activeMetricFields.length > 0 && (
            <div className="grid grid-cols-3 gap-1 bg-canvas p-1 rounded border border-line-muted font-mono text-[10px] tabular-nums">
              {activeMetricFields.map((f, idx) => {
                const val = getNestedMetricValue(version.metrics, f.key);
                return (
                  <div key={`${f.key}-${idx}`} className="flex flex-col items-center min-w-0">
                    <span className="text-ink-muted text-[8px] uppercase tracking-wider truncate w-full text-center">
                      {f.label.trim() || f.key}
                    </span>
                    <span className="font-semibold text-ink mt-0.5 truncate w-full text-center">
                      {formatMetricValue(val)}
                    </span>
                  </div>
                );
              })}
            </div>
          )}

          {/* 底部去色化操作栏 */}
          <div className="pt-1.5 border-t border-line-muted flex items-center justify-between text-[10px]">
            <div className="flex items-center space-x-1">
              <button
                onClick={handleCopyPath}
                className="flex items-center space-x-0.5 px-1.5 py-0.5 bg-subtle hover:bg-hover text-ink-secondary hover:text-ink rounded border border-line-muted transition-colors font-mono"
                title="复制路径"
              >
                <Copy className="w-2.5 h-2.5 text-ink-muted" />
                <span>路径</span>
              </button>

              <button
                onClick={handleEvolve}
                className="flex items-center space-x-0.5 px-1.5 py-0.5 bg-subtle hover:bg-hover text-ink-secondary hover:text-ink rounded border border-line-muted transition-colors"
                title="新建版本"
              >
                <GitFork className="w-2.5 h-2.5 text-ink-muted" />
                <span>派生</span>
              </button>

              <button
                onClick={handleDiffWithParent}
                className="flex items-center space-x-0.5 px-1.5 py-0.5 bg-subtle hover:bg-hover text-ink-secondary hover:text-ink rounded border border-line-muted transition-colors"
                title="比对差异"
              >
                <ArrowLeftRight className="w-2.5 h-2.5 text-ink-muted" />
                <span>比对</span>
              </button>
            </div>

            <div className="flex items-center space-x-0.5">
              <button
                onClick={(e) => {
                  e.stopPropagation();
                  toggleLock(version.id);
                }}
                className="p-1 hover:bg-hover rounded transition-colors"
                title={isLocked ? '解除锁定' : '锁定版本'}
              >
                {isLocked ? (
                  <Lock className="w-3 h-3 text-warn-fg" />
                ) : (
                  <Unlock className="w-3 h-3 text-ink-muted hover:text-ink" />
                )}
              </button>

              <button
                onClick={(e) => {
                  e.stopPropagation();
                  if (!isActive) {
                    activateVersion(version.id);
                  }
                }}
                className="p-1 hover:bg-hover rounded transition-colors"
                title={isActive ? '当前活动版本' : '设为活动版本'}
              >
                {isActive ? (
                  <span className="inline-flex items-center justify-center w-3 h-3">
                    <span className="w-2 h-2 rounded-full bg-good-fg" />
                  </span>
                ) : (
                  <span className="inline-flex items-center justify-center w-3 h-3">
                    <span className="w-1.5 h-1.5 rounded-full border border-ink-muted hover:border-good-fg" />
                  </span>
                )}
              </button>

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
                    ? 'text-ink-muted cursor-not-allowed opacity-35'
                    : 'text-ink-muted hover:text-danger-fg hover:bg-hover'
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
