export interface MetricFieldConfig {
  key: string;
  label: string;
  format?: 'percent' | 'number' | 'currency' | string;
}

export interface MetricDisplayConfig {
  source_file: string;
  fields: MetricFieldConfig[];
  match_key?: string;
  profiles?: Record<string, MetricFieldConfig[]>;
}

export interface VersionMeta {
  name?: string;
  parents: string[];
  branch: string;
  title: string;
  created_at: string;
  summary: string;
}

export interface UpdateVersionRequest {
  name?: string;
  title?: string;
  summary?: string;
}

export interface VersionDetail {
  id: string;
  meta: VersionMeta;
  is_locked: boolean;
  is_active: boolean;
  tags: string[];
  metrics?: Record<string, any>;
}

export interface WorkspaceIndex {
  workspace_name: string;
  active_version: string | null;
  active_branch: string;
  next_version_id: number;
  metric_display?: MetricDisplayConfig;
  branches: Record<string, string>;
  tags: Record<string, string>;
  versions: Record<string, VersionMeta>;
}

export interface NodePosition {
  x: number;
  y: number;
}

export interface DagNodeData extends Record<string, unknown> {
  id: string;
  version: VersionDetail;
}

export interface DagNode {
  id: string;
  type: string;
  position: NodePosition;
  data: DagNodeData;
}

export interface DagEdge {
  id: string;
  source: string;
  target: string;
  label?: string;
  animated?: boolean;
}

export interface DagGraph {
  nodes: DagNode[];
  edges: DagEdge[];
}

export interface WorkspaceOverview {
  active: boolean;
  workspace_path: string | null;
  workspace: WorkspaceIndex | null;
  dag: DagGraph | null;
  recent_workspaces: string[];
}

export type FileChangeStatus = 'added' | 'deleted' | 'modified' | 'unchanged';

export interface ChangedFileInfo {
  path: string;
  status: FileChangeStatus;
  is_binary: boolean;
  base_size: number;
  target_size: number;
}

export interface FileDiffDetail {
  path: string;
  base_content: string;
  target_content: string;
  language: string;
  is_binary: boolean;
}

export interface DiffResponse {
  base_version: string;
  target_version: string;
  changed_files: ChangedFileInfo[];
  file_diff?: FileDiffDetail;
}

export interface FileNode {
  path: string;
  size: number;
  is_binary: boolean;
}

export interface TrashItem {
  version_id: string;
  deleted_at: string;
  original_meta?: VersionMeta;
}

export interface BackupItem {
  filename: string;
  created_at: string;
  size_bytes: number;
  note?: string;
}

export interface GlobalConfig {
  recent_workspaces: string[];
  editor_command: string;
  server_port: number;
  theme: string;
}

export interface ReindexResponse {
  scanned_count: number;
  fixed_nodes: number;
  cleaned_broken_references: string[];
}

export interface DirEntryItem {
  name: string;
  path: string;
  is_dir: boolean;
}

export interface BrowseDirsResponse {
  current_path: string;
  parent_path: string | null;
  drives: string[];
  entries: DirEntryItem[];
}

