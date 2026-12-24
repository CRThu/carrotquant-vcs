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
  getMiniMapNodeFill,
  getMiniMapNodeStroke,
} from '../../utils/branchColors';
import { matchesVersionSearch } from '../../utils/versionUtils';

const nodeTypes = {
  strategyNode: StrategyNode,
};

// 小地图微缩纯色节点（通透现代纯色块 + 柔和主题边框，清晰明了，且颜色严格跟随 branch）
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
      fill={color || 'rgba(16, 185, 129, 0.75)'}
      stroke={selected ? '#ffffff' : (strokeColor || 'rgba(255, 255, 255, 0.25)')}
      strokeWidth={selected ? 8 : 3}
    />
  );
};

// 自动居中与严格对称视口适配组件（纯几何精确推导，四边等距对称）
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
  const { setViewport } = useReactFlow();

  const [layoutMode, setLayoutMode] = useState<LayoutMode>('lane');
  const [selectedBranch, setSelectedBranch] = useState<string | null>(null);
  const [isBranchListOpen, setIsBranchListOpen] = useState<boolean>(true);
  const [showMiniMap, setShowMiniMap] = useState<boolean>(true);

  const rawDag = overview?.dag;

  // 切换工作区时重置分支过滤，避免两个工作区含同名分支时静默沿用旧过滤
  useEffect(() => {
    setSelectedBranch(null);
  }, [overview?.workspace_path]);

  useEffect(() => {
    if (selectedBranch && !overview?.workspace?.branches?.[selectedBranch]) {
      setSelectedBranch(null);
    }
  }, [overview?.workspace?.branches, selectedBranch]);

  // 1. 纯拓扑与排版计算（仅随 DAG 与布局模式变化，避免点击节点/搜索/过滤分支时覆盖用户拖拽坐标）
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
        stroke: '#475569',
        strokeWidth: 1.5,
        transition: 'stroke 0.2s ease, stroke-width 0.2s ease',
      },
      markerEnd: {
        type: MarkerType.ArrowClosed,
        color: '#64748b',
        width: 14,
        height: 14,
      },
    }));

    const result = computeLayout(layoutMode, rawDag.nodes, edges);
    return { layoutedNodes: result.nodes, layoutedEdges: result.edges, orderedBranches: result.orderedBranches };
  }, [rawDag, layoutMode]);

  useEffect(() => {
    if (orderedBranches.length > 0) {
      registerBranches(orderedBranches);
    }
  }, [orderedBranches]);

  const [nodes, setNodes, onNodesChange] = useNodesState<Node<DagNodeData>>(layoutedNodes);
  const [edges, setEdges, onEdgesChange] = useEdgesState<Edge>(layoutedEdges);

  // 拓扑或布局模式变更时更新节点坐标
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
            transition: 'opacity 0.2s ease',
          },
        };
      })
    );
    setEdges(layoutedEdges);
    // 刻意仅在 layoutedNodes/layoutedEdges 变更时重设坐标，高亮状态由下方 effect 原地更新
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [layoutedNodes, layoutedEdges, setNodes, setEdges]);

  // 2. 选中/搜索/分支过滤仅原地更新样式与高亮，保留用户拖拽后的节点坐标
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
            transition: 'opacity 0.2s ease',
          },
        };
      })
    );
    setEdges((prev) =>
      prev.map((e) => {
        const isConnected =
          Boolean(selectedVersionId) && (e.source === selectedVersionId || e.target === selectedVersionId);
        const stroke = isConnected ? '#10b981' : '#475569';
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
            transition: 'stroke 0.2s ease, stroke-width 0.2s ease',
          },
          markerEnd: {
            type: MarkerType.ArrowClosed,
            color: isConnected ? '#10b981' : '#64748b',
            width: 14,
            height: 14,
          },
        };
      })
    );
  }, [searchQuery, selectedBranch, selectedVersionId, setNodes, setEdges]);

  const onNodeClick = useCallback(
    (_: React.MouseEvent, node: Node) => {
      selectVersion(node.id);
    },
    [selectVersion]
  );

  const onPaneClick = useCallback(() => {
    selectVersion(null);
  }, [selectVersion]);

  // 一键重置排版与严格对称居中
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

  // 标识工作区拓扑唯一性（包含路径与节点 ID 签名，确保切换同名工作区或等量替换时重新居中）
  const nodesSignature = layoutedNodes.map((n) => n.id).join(',');
  const triggerKey = `${overview?.workspace_path || overview?.workspace?.workspace_name || 'ws'}_${layoutMode}_${nodesSignature}`;

  return (
    <div className="flex-1 h-full w-full bg-[#0b0f19] relative overflow-hidden">
      {/* 拓扑控制与分支泳道面板 */}
      <div className="absolute top-3 left-3 z-10 flex flex-col gap-1.5 pointer-events-auto">
        {/* 紧凑图标排版模式切换栏 */}
        <div className="flex items-center gap-1 bg-[#111827]/90 backdrop-blur-md border border-slate-800 p-1 rounded-lg shadow-xl">
          <div className="flex items-center bg-slate-950/80 p-0.5 rounded-md border border-slate-800">
            <button
              onClick={() => setLayoutMode('lane')}
              className={`p-1.5 rounded transition-all ${
                layoutMode === 'lane'
                  ? 'bg-emerald-500/20 text-emerald-300 border border-emerald-500/40 shadow-sm'
                  : 'text-slate-400 hover:text-slate-200 border border-transparent'
              }`}
              title="分支横向泳道视图"
              aria-label="分支泳道视图"
            >
              <Rows3 size={13} />
            </button>
            <button
              onClick={() => setLayoutMode('compact')}
              className={`p-1.5 rounded transition-all ${
                layoutMode === 'compact'
                  ? 'bg-emerald-500/20 text-emerald-300 border border-emerald-500/40 shadow-sm'
                  : 'text-slate-400 hover:text-slate-200 border border-transparent'
              }`}
              title="紧凑拓扑视图"
              aria-label="紧凑拓扑视图"
            >
              <LayoutGrid size={13} />
            </button>
          </div>

          <div className="w-[1px] h-3.5 bg-slate-800 mx-0.5" />

          <button
            onClick={() => setShowMiniMap(!showMiniMap)}
            className={`p-1.5 rounded transition-all ${
              showMiniMap
                ? 'text-emerald-400 bg-emerald-950/40 border border-emerald-800/50'
                : 'text-slate-400 hover:text-slate-200 hover:bg-slate-800 border border-transparent'
            }`}
            title={showMiniMap ? '隐藏小地图' : '显示小地图'}
            aria-label="切换小地图"
          >
            <Map size={13} />
          </button>

          <button
            onClick={handleResetLayout}
            className="p-1.5 rounded text-slate-400 hover:text-slate-200 hover:bg-slate-800 transition-colors border border-transparent hover:border-slate-700"
            title="一键重置默认排版并全景居中"
            aria-label="重置排版"
          >
            <RotateCcw size={13} />
          </button>
        </div>

        {/* 泳道模式下的分支导览列表（支持 +/- 折叠展开） */}
        {layoutMode === 'lane' && orderedBranches.length > 1 && (
          <div className="flex flex-col bg-[#111827]/85 backdrop-blur-md border border-slate-800/80 rounded-lg shadow-xl overflow-hidden min-w-[130px]">
            {/* 分支折叠标题栏 */}
            <div
              onClick={() => setIsBranchListOpen(!isBranchListOpen)}
              className="flex items-center justify-between px-2 py-1.5 bg-slate-900/60 hover:bg-slate-800/50 cursor-pointer select-none transition-colors border-b border-slate-800/50"
            >
              <span className="text-[10px] text-slate-400 font-mono font-medium flex items-center gap-1">
                <GitBranch className="w-3 h-3 text-emerald-400" />
                分支 ({orderedBranches.length})
              </span>
              <button
                type="button"
                className="text-slate-400 hover:text-slate-200 transition-colors p-0.5"
                title={isBranchListOpen ? '折叠分支列表' : '展开分支列表'}
              >
                {isBranchListOpen ? <Minus size={10} /> : <Plus size={10} />}
              </button>
            </div>

            {/* 分支清单 */}
            {isBranchListOpen && (
              <div className="p-1.5 flex flex-col gap-0.5 max-h-40 overflow-y-auto scrollbar-thin">
                {orderedBranches.map((branch) => {
                  const isCurrent = selectedBranch === branch;
                  return (
                    <button
                      key={branch}
                      onClick={() => setSelectedBranch(isCurrent ? null : branch)}
                      className={`px-2 py-0.5 rounded text-left text-[10px] font-mono transition-colors flex items-center justify-between gap-2 ${
                        isCurrent
                          ? 'bg-emerald-500/20 text-emerald-300 border border-emerald-500/40 font-medium'
                          : 'bg-slate-900/50 hover:bg-slate-800 text-slate-300 border border-transparent'
                      }`}
                      title={`点击过滤 ${branch}`}
                    >
                      <span className="truncate max-w-[110px]">{branch}</span>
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
          color="#1e293b"
          gap={24}
          size={1.2}
          variant={BackgroundVariant.Dots}
        />
        <Controls
          showInteractive={false}
          position="bottom-right"
          className="!bg-[#111827]/90 !border-[#1e293b] !rounded-lg !overflow-hidden !shadow-xl !backdrop-blur-sm [&>button]:!bg-[#111827] [&>button]:!border-[#1e293b] [&>button]:!text-slate-400 [&>button:hover]:!bg-slate-800"
        />
        {showMiniMap ? (
          <Panel position="bottom-left" className="!m-0 !mb-3 !ml-3 pointer-events-auto">
            <div className="flex flex-col bg-[#111827]/95 border border-slate-800/90 rounded-lg shadow-2xl backdrop-blur-md overflow-hidden">
              {/* 顶部微型操作栏（右对齐折叠按钮，避免与 SVG 画布冲突） */}
              <div className="flex items-center justify-between px-2 py-0.5 bg-slate-900/60 border-b border-slate-800/60">
                <Map size={11} className="text-slate-500" />
                <button
                  type="button"
                  onClick={() => setShowMiniMap(false)}
                  className="text-slate-400 hover:text-slate-200 transition-colors p-0.5 rounded hover:bg-slate-800"
                  title="折叠小地图"
                  aria-label="折叠小地图"
                >
                  <Minus size={11} />
                </button>
              </div>
              <MiniMap
                style={{ width: 192, height: 116 }}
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
                maskColor="rgba(11, 15, 25, 0.6)"
                maskStrokeColor="rgba(148, 163, 184, 0.45)"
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
              className="p-2 bg-[#111827]/90 hover:bg-slate-800 border border-slate-800 text-slate-400 hover:text-slate-200 rounded-lg shadow-xl backdrop-blur-md transition-all flex items-center justify-center gap-1"
              title="展开小地图"
              aria-label="展开小地图"
            >
              <Map size={13} className="text-emerald-400" />
              <Plus size={11} className="text-slate-400" />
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

