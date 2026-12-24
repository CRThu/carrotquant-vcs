import React, { useState, useMemo, useCallback, useEffect, useRef } from 'react';
import {
  ReactFlow,
  ReactFlowProvider,
  useReactFlow,
  useNodesState,
  useEdgesState,
  Background,
  Controls,
  MiniMap,
  Panel,
  Node,
  Edge,
  MarkerType,
  BackgroundVariant,
  MiniMapNodeProps,
} from '@xyflow/react';
import '@xyflow/react/dist/style.css';
import { GitBranch, Rows3, LayoutGrid, RotateCcw, Plus, Minus, Map } from 'lucide-react';

import { useWorkspaceStore } from '../../store/workspaceStore';
import { StrategyNode } from '../../components/StrategyNode';
import { DagNodeData } from '../../types';
import { computeLayout, calculateSymmetricalViewport, LayoutMode } from './layoutEngines';
import {
  registerBranches,
  getBranchHexColor,
  getMiniMapNodeFill,
  getMiniMapNodeStroke,
} from '../../utils/branchColors';
import { matchesVersionSearch } from '../../utils/versionUtils';
import { useTheme } from '../../utils/theme';

const nodeTypes = {
  strategyNode: StrategyNode,
};

const MiniMapBlockNode: React.FC<MiniMapNodeProps> = ({
  x,
  y,
  width,
  height,
  color,
  strokeColor,
  selected,
  onClick,
  id,
}) => {
  return (
    <rect
      onClick={(e) => onClick?.(e, id)}
      className="cursor-pointer"
      x={x}
      y={y}
      rx={6}
      ry={6}
      width={width}
      height={height}
      fill={color || 'var(--accent)'}
      stroke={selected ? 'var(--text-primary)' : (strokeColor || 'var(--border-default)')}
      strokeWidth={selected ? 8 : 3}
    />
  );
};

const FitViewWatcher: React.FC<{
  nodes: Node<DagNodeData>[];
  triggerKey: string;
}> = ({ nodes, triggerKey }) => {
  const { setViewport } = useReactFlow();
  const fittedRef = useRef<string>('');

  useEffect(() => {
    if (triggerKey && fittedRef.current !== triggerKey && nodes.length > 0) {
      const timer = setTimeout(() => {
        const container = document.querySelector('.react-flow');
        if (container) {
          fittedRef.current = triggerKey;
          const vp = calculateSymmetricalViewport(
            nodes,
            container.clientWidth,
            container.clientHeight,
            0.12
          );
          setViewport(vp, { duration: 250 });
        }
      }, 80);
      return () => clearTimeout(timer);
    }
  }, [triggerKey, nodes, setViewport]);

  return null;
};

const DagCanvasInner: React.FC = () => {
  const { overview, searchQuery, selectedVersionId, selectVersion } = useWorkspaceStore();
  const { resolvedTheme } = useTheme();
  const { setViewport } = useReactFlow();

  const [layoutMode, setLayoutMode] = useState<LayoutMode>('lane');
  const [selectedBranch, setSelectedBranch] = useState<string | null>(null);
  const [isBranchListOpen, setIsBranchListOpen] = useState<boolean>(false);
  const [showMiniMap, setShowMiniMap] = useState<boolean>(true);

  const edgeDefault = resolvedTheme === 'dark' ? '#484f58' : '#8c959f';
  const edgeArrow = resolvedTheme === 'dark' ? '#6e7681' : '#6e7781';
  const edgeHighlight = resolvedTheme === 'dark' ? '#58a6ff' : '#0969da';
  const dotColor = resolvedTheme === 'dark' ? '#21262d' : '#d8dee4';
  const maskColor = resolvedTheme === 'dark' ? 'rgba(13, 17, 23, 0.65)' : 'rgba(246, 248, 250, 0.65)';
  const maskStroke = resolvedTheme === 'dark' ? 'rgba(139, 148, 158, 0.45)' : 'rgba(101, 109, 118, 0.45)';

  const rawDag = overview?.dag;

  useEffect(() => {
    setSelectedBranch(null);
  }, [overview?.workspace_path]);

  useEffect(() => {
    if (selectedBranch && !overview?.workspace?.branches?.[selectedBranch]) {
      setSelectedBranch(null);
    }
  }, [overview?.workspace?.branches, selectedBranch]);

  const { layoutedNodes, layoutedEdges, orderedBranches } = useMemo(() => {
    if (!rawDag || !rawDag.nodes || rawDag.nodes.length === 0) {
      return { layoutedNodes: [] as Node<DagNodeData>[], layoutedEdges: [] as Edge[], orderedBranches: [] as string[] };
    }

    const edges: Edge[] = (rawDag.edges || []).map((e) => ({
      id: e.id,
      source: e.source,
      target: e.target,
      type: 'bezier',
      style: {
        stroke: edgeDefault,
        strokeWidth: 1.5,
      },
      markerEnd: {
        type: MarkerType.ArrowClosed,
        color: edgeArrow,
        width: 14,
        height: 14,
      },
    }));

    const result = computeLayout(layoutMode, rawDag.nodes, edges);
    return { layoutedNodes: result.nodes, layoutedEdges: result.edges, orderedBranches: result.orderedBranches };
  }, [rawDag, layoutMode, edgeDefault, edgeArrow]);

  useEffect(() => {
    if (orderedBranches.length > 0) {
      registerBranches(orderedBranches);
    }
  }, [orderedBranches]);

  const [nodes, setNodes, onNodesChange] = useNodesState<Node<DagNodeData>>(layoutedNodes);
  const [edges, setEdges, onEdgesChange] = useEdgesState<Edge>(layoutedEdges);

  useEffect(() => {
    setNodes(
      layoutedNodes.map((n) => {
        const meta = n.data?.version?.meta;
        const isMatch =
          matchesVersionSearch(n.id, meta, searchQuery) &&
          (!selectedBranch || (meta?.branch || '') === selectedBranch);
        return {
          ...n,
          selected: n.id === selectedVersionId,
          style: {
            opacity: isMatch ? 1 : 0.2,
            transition: 'opacity 0.15s ease',
          },
        };
      })
    );
    setEdges(layoutedEdges);
    // 刻意仅在 layoutedNodes/layoutedEdges 变更时重设坐标，高亮状态由下方 effect 原地更新
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [layoutedNodes, layoutedEdges, setNodes, setEdges]);

  useEffect(() => {
    setNodes((prev) =>
      prev.map((n) => {
        const meta = n.data?.version?.meta;
        const isMatch =
          matchesVersionSearch(n.id, meta, searchQuery) &&
          (!selectedBranch || (meta?.branch || '') === selectedBranch);
        const isSelected = n.id === selectedVersionId;
        const nextOpacity = isMatch ? 1 : 0.2;
        if (n.selected === isSelected && n.style?.opacity === nextOpacity) {
          return n;
        }
        return {
          ...n,
          selected: isSelected,
          style: {
            ...n.style,
            opacity: nextOpacity,
            transition: 'opacity 0.15s ease',
          },
        };
      })
    );
    setEdges((prev) =>
      prev.map((e) => {
        const isConnected =
          Boolean(selectedVersionId) && (e.source === selectedVersionId || e.target === selectedVersionId);
        const stroke = isConnected ? edgeHighlight : edgeDefault;
        const strokeWidth = isConnected ? 2 : 1.5;
        if (e.style?.stroke === stroke && e.style?.strokeWidth === strokeWidth) {
          return e;
        }
        return {
          ...e,
          style: {
            ...e.style,
            stroke,
            strokeWidth,
          },
          markerEnd: {
            type: MarkerType.ArrowClosed,
            color: isConnected ? edgeHighlight : edgeArrow,
            width: 14,
            height: 14,
          },
        };
      })
    );
  }, [searchQuery, selectedBranch, selectedVersionId, edgeHighlight, edgeDefault, edgeArrow, setNodes, setEdges]);

  const onNodeClick = useCallback(
    (_: React.MouseEvent, node: Node) => {
      selectVersion(node.id);
    },
    [selectVersion]
  );

  const onPaneClick = useCallback(() => {
    selectVersion(null);
  }, [selectVersion]);

  const handleResetLayout = useCallback(() => {
    setNodes(layoutedNodes);
    setEdges(layoutedEdges);
    const container = document.querySelector('.react-flow');
    if (container) {
      const vp = calculateSymmetricalViewport(
        layoutedNodes,
        container.clientWidth,
        container.clientHeight,
        0.12
      );
      setViewport(vp, { duration: 250 });
    }
  }, [layoutedNodes, layoutedEdges, setNodes, setEdges, setViewport]);

  const nodesSignature = layoutedNodes.map((n) => n.id).join(',');
  const triggerKey = `${overview?.workspace_path || overview?.workspace?.workspace_name || 'ws'}_${layoutMode}_${nodesSignature}`;

  return (
    <div className="flex-1 h-full w-full bg-canvas relative overflow-hidden">
      {/* 拓扑控制与分支泳道面板（实色低开销，零模糊） */}
      <div className="absolute top-3 left-3 z-10 flex flex-col gap-1.5 pointer-events-auto">
        <div className="flex items-center gap-1 bg-surface border border-line p-1 rounded-lg shadow-sm">
          <div className="flex items-center bg-canvas p-0.5 rounded-md border border-line-muted">
            <button
              onClick={() => setLayoutMode('lane')}
              className={`p-1.5 rounded transition-colors ${
                layoutMode === 'lane'
                  ? 'bg-accent-soft text-accent border border-accent-border'
                  : 'text-ink-muted hover:text-ink border border-transparent'
              }`}
              title="分支横向泳道视图"
              aria-label="分支泳道视图"
            >
              <Rows3 size={13} />
            </button>
            <button
              onClick={() => setLayoutMode('compact')}
              className={`p-1.5 rounded transition-colors ${
                layoutMode === 'compact'
                  ? 'bg-accent-soft text-accent border border-accent-border'
                  : 'text-ink-muted hover:text-ink border border-transparent'
              }`}
              title="紧凑拓扑视图"
              aria-label="紧凑拓扑视图"
            >
              <LayoutGrid size={13} />
            </button>
          </div>

          <div className="w-[1px] h-3.5 bg-line mx-0.5" />

          <button
            onClick={() => setShowMiniMap(!showMiniMap)}
            className={`p-1.5 rounded transition-colors ${
              showMiniMap
                ? 'text-accent bg-accent-soft border border-accent-border'
                : 'text-ink-muted hover:text-ink hover:bg-hover border border-transparent'
            }`}
            title={showMiniMap ? '隐藏小地图' : '显示小地图'}
            aria-label="切换小地图"
          >
            <Map size={13} />
          </button>

          <button
            onClick={handleResetLayout}
            className="p-1.5 rounded text-ink-muted hover:text-ink hover:bg-hover transition-colors border border-transparent"
            title="一键重置默认排版并全景居中"
            aria-label="重置排版"
          >
            <RotateCcw size={13} />
          </button>
        </div>

        {layoutMode === 'lane' && orderedBranches.length > 1 && (
          <div className="flex flex-col bg-surface border border-line rounded-lg shadow-sm overflow-hidden min-w-[132px]">
            <div
              onClick={() => setIsBranchListOpen(!isBranchListOpen)}
              className="flex items-center justify-between px-2 py-1.5 bg-subtle hover:bg-hover cursor-pointer select-none transition-colors border-b border-line-muted"
            >
              <span className="text-[10px] text-ink-secondary font-mono font-medium flex items-center gap-1 tabular-nums">
                <GitBranch className="w-3 h-3 text-ink-muted" />
                分支 ({orderedBranches.length})
              </span>
              <button
                type="button"
                className="text-ink-muted hover:text-ink transition-colors p-0.5"
                title={isBranchListOpen ? '折叠分支列表' : '展开分支列表'}
              >
                {isBranchListOpen ? <Minus size={10} /> : <Plus size={10} />}
              </button>
            </div>

            {isBranchListOpen && (
              <div className="p-1.5 flex flex-col gap-0.5 max-h-40 overflow-y-auto">
                {orderedBranches.map((branch) => {
                  const isCurrent = selectedBranch === branch;
                  const dotHex = getBranchHexColor(branch);
                  return (
                    <button
                      key={branch}
                      onClick={() => setSelectedBranch(isCurrent ? null : branch)}
                      className={`px-2 py-0.5 rounded text-left text-[10px] font-mono transition-colors flex items-center gap-1.5 ${
                        isCurrent
                          ? 'bg-accent-soft text-accent border border-accent-border font-medium'
                          : 'hover:bg-hover text-ink-secondary hover:text-ink border border-transparent'
                      }`}
                      title={`点击过滤 ${branch}`}
                    >
                      <span
                        className="w-1.5 h-1.5 rounded-full shrink-0"
                        style={{ backgroundColor: dotHex }}
                      />
                      <span className="truncate max-w-[108px]">{branch}</span>
                    </button>
                  );
                })}
              </div>
            )}
          </div>
        )}
      </div>

      <ReactFlow
        nodes={nodes}
        edges={edges}
        nodeTypes={nodeTypes}
        onNodesChange={onNodesChange}
        onEdgesChange={onEdgesChange}
        onNodeClick={onNodeClick}
        onPaneClick={onPaneClick}
        panOnDrag={[0, 1, 2]}
        selectionOnDrag={false}
        panOnScroll={false}
        zoomOnScroll={true}
        nodesDraggable={true}
        nodesConnectable={false}
        elementsSelectable={true}
        fitView
        fitViewOptions={{ padding: 0.2 }}
        minZoom={0.05}
        maxZoom={2.0}
        defaultEdgeOptions={{
          type: 'bezier',
        }}
        proOptions={{ hideAttribution: true }}
      >
        <FitViewWatcher nodes={layoutedNodes} triggerKey={triggerKey} />
        <Background
          color={dotColor}
          gap={24}
          size={1.2}
          variant={BackgroundVariant.Dots}
        />
        <Controls
          showInteractive={false}
          position="bottom-right"
          className="!bg-surface !border-line !rounded-lg !overflow-hidden !shadow-sm"
        />
        {showMiniMap ? (
          <Panel position="bottom-left" className="!m-0 !mb-3 !ml-3 pointer-events-auto">
            <div className="flex flex-col bg-surface border border-line rounded-lg shadow-sm overflow-hidden">
              <div className="flex items-center justify-between px-2 py-0.5 bg-subtle border-b border-line-muted">
                <Map size={11} className="text-ink-muted" />
                <button
                  type="button"
                  onClick={() => setShowMiniMap(false)}
                  className="text-ink-muted hover:text-ink transition-colors p-0.5 rounded hover:bg-hover"
                  title="折叠小地图"
                  aria-label="折叠小地图"
                >
                  <Minus size={11} />
                </button>
              </div>
              <MiniMap
                style={{ width: 184, height: 112 }}
                nodeComponent={MiniMapBlockNode}
                pannable={true}
                zoomable={true}
                offsetScale={12}
                nodeColor={(n: any) => {
                  const isSelected = n.id === selectedVersionId;
                  const isActive = Boolean(n.data?.version?.is_active);
                  return getMiniMapNodeFill(n.data?.version?.meta?.branch, isSelected, isActive);
                }}
                nodeStrokeColor={(n: any) => {
                  const isSelected = n.id === selectedVersionId;
                  const isActive = Boolean(n.data?.version?.is_active);
                  return getMiniMapNodeStroke(n.data?.version?.meta?.branch, isSelected, isActive);
                }}
                maskColor={maskColor}
                maskStrokeColor={maskStroke}
                maskStrokeWidth={1}
                className="!static !m-0 !bg-transparent !border-0 !shadow-none !rounded-none [&>svg]:!w-full [&>svg]:!h-full [&>svg]:!block"
              />
            </div>
          </Panel>
        ) : (
          <Panel position="bottom-left" className="!m-0 !mb-3 !ml-3 pointer-events-auto">
            <button
              type="button"
              onClick={() => setShowMiniMap(true)}
              className="p-2 bg-surface hover:bg-hover border border-line text-ink-muted hover:text-ink rounded-lg shadow-sm transition-colors flex items-center justify-center gap-1"
              title="展开小地图"
              aria-label="展开小地图"
            >
              <Map size={13} />
              <Plus size={11} />
            </button>
          </Panel>
        )}
      </ReactFlow>
    </div>
  );
};

export const DagCanvas: React.FC = () => {
  return (
    <ReactFlowProvider>
      <DagCanvasInner />
    </ReactFlowProvider>
  );
};
