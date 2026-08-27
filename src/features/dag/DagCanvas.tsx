import React, { useMemo, useCallback } from 'react';
import {
  ReactFlow,
  Background,
  Controls,
  MiniMap,
  useNodesState,
  useEdgesState,
  Node,
  Edge,
  MarkerType,
  BackgroundVariant,
} from '@xyflow/react';
import '@xyflow/react/dist/style.css';
import dagre from '@dagrejs/dagre';

import { useWorkspaceStore } from '../../store/workspaceStore';
import { StrategyNode } from '../../components/StrategyNode';
import { DagNode, DagNodeData } from '../../types';

const nodeTypes = {
  strategyNode: StrategyNode,
};

const NODE_WIDTH = 316;
const NODE_HEIGHT = 200;

// Dagre 自动排版计算
function getLayoutedElements(
  nodes: DagNode[],
  edges: Edge[],
  direction: 'LR' | 'TB' = 'LR'
) {
  const dagreGraph = new dagre.graphlib.Graph();
  dagreGraph.setDefaultEdgeLabel(() => ({}));
  dagreGraph.setGraph({
    rankdir: direction,
    nodesep: 48,
    ranksep: 100,
  });

  nodes.forEach((node) => {
    dagreGraph.setNode(node.id, { width: NODE_WIDTH, height: NODE_HEIGHT });
  });

  edges.forEach((edge) => {
    dagreGraph.setEdge(edge.source, edge.target);
  });

  dagre.layout(dagreGraph);

  const layoutedNodes: Node<DagNodeData>[] = nodes.map((node) => {
    const nodeWithPosition = dagreGraph.node(node.id);
    return {
      id: node.id,
      type: 'strategyNode',
      data: node.data,
      position: {
        x: nodeWithPosition.x - NODE_WIDTH / 2,
        y: nodeWithPosition.y - NODE_HEIGHT / 2,
      },
    };
  });

  return { nodes: layoutedNodes, edges };
}

export const DagCanvas: React.FC = () => {
  const { overview, searchQuery, selectedVersionId, selectVersion } = useWorkspaceStore();

  const rawDag = overview?.dag;

  // 构造并计算排版后的节点与连线
  const { layoutedNodes, layoutedEdges } = useMemo(() => {
    if (!rawDag || rawDag.nodes.length === 0) {
      return { layoutedNodes: [] as Node<DagNodeData>[], layoutedEdges: [] as Edge[] };
    }

    const edges: Edge[] = rawDag.edges.map((e) => ({
      id: e.id,
      source: e.source,
      target: e.target,
      animated: false,
      style: { stroke: '#334155', strokeWidth: 1.5 },
      markerEnd: {
        type: MarkerType.ArrowClosed,
        color: '#10b981',
        width: 12,
        height: 12,
      },
    }));

    const result = getLayoutedElements(rawDag.nodes, edges, 'LR');

    // 过滤与高亮
    const finalNodes: Node<DagNodeData>[] = result.nodes.map((n) => {
      const matchQuery =
        !searchQuery ||
        n.id.toLowerCase().includes(searchQuery.toLowerCase()) ||
        n.data.version.meta.title.toLowerCase().includes(searchQuery.toLowerCase()) ||
        n.data.version.meta.branch.toLowerCase().includes(searchQuery.toLowerCase());

      return {
        ...n,
        selected: n.id === selectedVersionId,
        style: {
          opacity: matchQuery ? 1 : 0.25,
          transition: 'opacity 0.2s ease',
        },
      };
    });

    return { layoutedNodes: finalNodes, layoutedEdges: result.edges };
  }, [rawDag, searchQuery, selectedVersionId]);

  const [nodes, setNodes, onNodesChange] = useNodesState<Node<DagNodeData>>(layoutedNodes);
  const [edges, setEdges, onEdgesChange] = useEdgesState<Edge>(layoutedEdges);

  // 同步 layout
  React.useEffect(() => {
    setNodes(layoutedNodes);
    setEdges(layoutedEdges);
  }, [layoutedNodes, layoutedEdges, setNodes, setEdges]);

  const onNodeClick = useCallback(
    (_: React.MouseEvent, node: Node) => {
      selectVersion(node.id);
    },
    [selectVersion]
  );

  const onPaneClick = useCallback(() => {
    selectVersion(null);
  }, [selectVersion]);

  return (
    <div className="flex-1 h-full w-full bg-[#0b0f19] relative overflow-hidden">
      <ReactFlow
        nodes={nodes}
        edges={edges}
        nodeTypes={nodeTypes}
        onNodesChange={onNodesChange}
        onEdgesChange={onEdgesChange}
        onNodeClick={onNodeClick}
        onPaneClick={onPaneClick}
        fitView
        minZoom={0.2}
        maxZoom={2.0}
        defaultEdgeOptions={{
          type: 'smoothstep',
        }}
        proOptions={{ hideAttribution: true }}
      >
        <Background
          color="#1e293b"
          gap={20}
          size={1.2}
          variant={BackgroundVariant.Dots}
        />
        <Controls
          position="bottom-right"
          className="!bg-[#111827]/90 !border-[#1e293b] !rounded-lg !overflow-hidden !shadow-xl !backdrop-blur-sm [&>button]:!bg-[#111827] [&>button]:!border-[#1e293b] [&>button]:!text-slate-400 [&>button:hover]:!bg-slate-800"
        />
        <MiniMap
          position="bottom-left"
          nodeColor={(n) => {
            if (n.id === selectedVersionId) return '#10b981';
            return '#334155';
          }}
          maskColor="rgba(11, 15, 25, 0.75)"
          className="!bg-[#111827]/90 !border-[#1e293b] !rounded-lg !overflow-hidden !shadow-2xl !backdrop-blur-sm !w-44 !h-28"
        />
      </ReactFlow>
    </div>
  );
};

