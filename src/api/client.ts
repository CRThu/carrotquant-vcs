import axios from 'axios';
import {
  BackupItem,
  BrowseDirsResponse,
  DiffResponse,
  FileNode,
  GlobalConfig,
  ReindexResponse,
  TrashItem,
  VersionDetail,
  WorkspaceOverview,
} from '../types';

const API_BASE = '/api/v1';

export const apiClient = axios.create({
  baseURL: API_BASE,
  timeout: 30000,
  headers: {
    'Content-Type': 'application/json',
  },
});

// 统一提取 API 错误信息
export function extractErrorMessage(err: any): string {
  if (err.response?.data?.error) {
    return err.response.data.error;
  }
  return err.message || '未知网络或服务器错误';
}

// ---------------- 0. 系统健康检测 ----------------

export async function checkHealth(): Promise<{ status: string; version: string }> {
  const res = await apiClient.get<{ status: string; version: string }>('/health');
  return res.data;
}

// ---------------- 1. 工作区与拓扑资源 ----------------

export async function getWorkspaceOverview(): Promise<WorkspaceOverview> {
  const res = await apiClient.get<WorkspaceOverview>('/workspace');
  return res.data;
}

export async function openWorkspace(path: string): Promise<WorkspaceOverview> {
  const res = await apiClient.put<{ success: boolean; workspace: WorkspaceOverview }>('/workspace', { path });
  return res.data.workspace;
}

export async function closeWorkspace(): Promise<WorkspaceOverview> {
  const res = await apiClient.post<WorkspaceOverview>('/workspace/close');
  return res.data;
}

export async function reindexWorkspace(): Promise<ReindexResponse> {
  const res = await apiClient.post<ReindexResponse>('/workspace/reindex');
  return res.data;
}

export async function getRecentWorkspaces(): Promise<string[]> {
  const res = await apiClient.get<string[]>('/workspace/recent');
  return res.data;
}

export async function removeRecentWorkspace(
  path?: string,
  cleanInvalid?: boolean
): Promise<string[]> {
  const params: Record<string, any> = {};
  if (path) params.path = path;
  if (cleanInvalid) params.clean_invalid = true;
  const res = await apiClient.delete<string[]>('/workspace/recent', { params });
  return res.data;
}

// ---------------- 2. 分支指针资源 ----------------

export async function getBranches(): Promise<Record<string, string>> {
  const res = await apiClient.get<Record<string, string>>('/branches');
  return res.data;
}

export async function createBranch(name: string, baseVersion: string): Promise<void> {
  await apiClient.post('/branches', { name, base_version: baseVersion });
}

export async function renameBranch(oldName: string, newName: string): Promise<void> {
  await apiClient.patch(`/branches/${encodeURIComponent(oldName)}`, { new_name: newName });
}

export async function deleteBranch(name: string): Promise<void> {
  await apiClient.delete(`/branches/${encodeURIComponent(name)}`);
}

// ---------------- 3. 策略版本生命周期 ----------------

export async function listVersions(branch?: string): Promise<VersionDetail[]> {
  const params = branch ? { branch } : {};
  const res = await apiClient.get<VersionDetail[]>('/versions', { params });
  return res.data;
}

export async function getVersion(id: string): Promise<VersionDetail> {
  const res = await apiClient.get<VersionDetail>(`/versions/${id}`);
  return res.data;
}

export async function updateVersionMeta(
  id: string,
  payload: { name?: string; title?: string; summary?: string }
): Promise<VersionDetail> {
  const res = await apiClient.patch<VersionDetail>(`/versions/${id}`, payload);
  return res.data;
}

export async function createVersion(payload: {
  name: string;
  branch: string;
  parent?: string | null;
  is_empty?: boolean;
  title: string;
  summary?: string;
}): Promise<VersionDetail> {
  const res = await apiClient.post<VersionDetail>('/versions', payload);
  return res.data;
}

export async function mergeVersions(payload: {
  name: string;
  branch: string;
  parents: string[];
  seed_parent?: string | null;
  title: string;
  summary?: string;
}): Promise<VersionDetail> {
  const res = await apiClient.post<VersionDetail>('/versions/merge', payload);
  return res.data;
}

export async function deleteVersion(id: string): Promise<void> {
  await apiClient.delete(`/versions/${id}`);
}

export async function activateVersion(id: string): Promise<void> {
  await apiClient.post(`/versions/${id}/activate`);
}

// ---------------- 4. 业务标签管理 ----------------

export async function getTags(): Promise<Record<string, string>> {
  const res = await apiClient.get<Record<string, string>>('/tags');
  return res.data;
}

export async function setTag(name: string, versionId: string): Promise<void> {
  await apiClient.post('/tags', { name, version_id: versionId });
}

export async function deleteTag(name: string): Promise<void> {
  await apiClient.delete(`/tags/${encodeURIComponent(name)}`);
}

// ---------------- 5. 差异比对资源 ----------------

export async function getDiff(base: string, target: string, path?: string): Promise<DiffResponse> {
  const params: Record<string, string> = { base, target };
  if (path) params.path = path;
  const res = await apiClient.get<DiffResponse>('/diff', { params });
  return res.data;
}

// ---------------- 6. 物理文件与流式直出 ----------------

export async function getVersionFiles(id: string): Promise<FileNode[]> {
  const res = await apiClient.get<{ files: FileNode[] }>(`/versions/${id}/files`);
  return res.data.files;
}

export async function getVersionFileContent(
  id: string,
  path: string
): Promise<{ path: string; content: string; mime_type: string }> {
  const res = await apiClient.get<{ path: string; content: string; mime_type: string }>(
    `/versions/${id}/files/content`,
    { params: { path } }
  );
  return res.data;
}

export function getRawFileUrl(id: string, path: string): string {
  return `${API_BASE}/versions/${id}/files/raw?path=${encodeURIComponent(path)}`;
}

// ---------------- 7. 极简物理锁定资源 ----------------

export async function lockVersion(id: string): Promise<void> {
  await apiClient.post(`/versions/${id}/lock`);
}

export async function unlockVersion(id: string): Promise<void> {
  await apiClient.delete(`/versions/${id}/lock`);
}

export async function clearAllLocks(): Promise<number> {
  const res = await apiClient.delete<{ success: boolean; cleared_locks_count: number }>('/locks');
  return res.data.cleared_locks_count;
}

// ---------------- 8. 安全回收站资源 ----------------

export async function listTrash(): Promise<TrashItem[]> {
  const res = await apiClient.get<{ items: TrashItem[] }>('/trash');
  return res.data.items;
}

export async function restoreTrash(id: string): Promise<void> {
  await apiClient.post(`/trash/${id}/restore`);
}

export async function purgeTrash(): Promise<void> {
  await apiClient.delete('/trash');
}

// ---------------- 9. 灾备归档资源 ----------------

export async function listBackups(): Promise<BackupItem[]> {
  const res = await apiClient.get<{ backups: BackupItem[] }>('/backups');
  return res.data.backups;
}

export async function createBackup(note?: string): Promise<BackupItem> {
  const res = await apiClient.post<BackupItem>('/backups', { note });
  return res.data;
}

export async function restoreBackup(filename: string): Promise<void> {
  await apiClient.post(`/backups/${encodeURIComponent(filename)}/restore`);
}

// ---------------- 10. 设置与配置资源 ----------------

export async function getGlobalConfig(): Promise<GlobalConfig> {
  const res = await apiClient.get<GlobalConfig>('/config');
  return res.data;
}

export async function updateGlobalConfig(payload: Partial<GlobalConfig>): Promise<void> {
  await apiClient.put('/config', payload);
}

export async function getWorkspaceConfig(): Promise<{ workspace_name: string; metric_display?: any }> {
  const res = await apiClient.get('/workspace/config');
  return res.data;
}

export async function updateWorkspaceConfig(payload: {
  workspace_name?: string;
  metric_display?: any;
}): Promise<void> {
  await apiClient.patch('/workspace/config', payload);
}

// ---------------- 11. 外部环境联动与目录浏览 ----------------

export async function openSystemTarget(target: 'ide' | 'explorer', versionId?: string): Promise<void> {
  await apiClient.post('/system/open', { target, version_id: versionId });
}

export async function browseDirectories(path?: string): Promise<BrowseDirsResponse> {
  const res = await apiClient.get<BrowseDirsResponse>('/system/browse-dirs', {
    params: path ? { path } : undefined,
  });
  return res.data;
}


