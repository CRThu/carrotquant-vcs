import axios from 'axios';
import {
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

let currentApiToken: string | null = null;

export function setApiToken(token: string | null): void {
  currentApiToken = token && token.trim() ? token.trim() : null;
}

export function getApiToken(): string | null {
  return currentApiToken;
}

// 启动时探测鉴权 Token：Tauri 桌面端自动从内核内存获取会话随机 Token；浏览器模式支持 URL ?token= 或构建变量
export async function initApiAuth(): Promise<void> {
  if (typeof window === 'undefined') return;
  if ('__TAURI_INTERNALS__' in window) {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      const cfg = await invoke<{ port: number; token: string }>('get_api_config');
      setApiToken(cfg.token);
      return;
    } catch (err) {
      console.error('获取 Tauri API Token 失败:', err);
    }
  }
  const urlToken = new URLSearchParams(window.location.search).get('token');
  const envToken = (import.meta as any).env?.VITE_API_TOKEN as string | undefined;
  setApiToken(urlToken || envToken || null);
}

apiClient.interceptors.request.use((config) => {
  if (currentApiToken) {
    config.headers = config.headers ?? {};
    config.headers.Authorization = `Bearer ${currentApiToken}`;
  }
  return config;
});

// 统一提取 API 错误信息
export function extractErrorMessage(err: any): string {
  return err.response?.data?.error || err.message || '未知网络或服务器错误';
}

const enc = encodeURIComponent;
const get = async <T>(url: string, params?: Record<string, any>): Promise<T> =>
  (params ? await apiClient.get<T>(url, { params }) : await apiClient.get<T>(url)).data;
const post = async <T = void>(url: string, data?: unknown): Promise<T> =>
  (data !== undefined ? await apiClient.post<T>(url, data) : await apiClient.post<T>(url)).data;
const put = async <T = void>(url: string, data?: unknown): Promise<T> =>
  (await apiClient.put<T>(url, data)).data;
const patch = async <T = void>(url: string, data?: unknown): Promise<T> =>
  (await apiClient.patch<T>(url, data)).data;
const del = async <T = void>(url: string, params?: Record<string, any>): Promise<T> =>
  (params ? await apiClient.delete<T>(url, { params }) : await apiClient.delete<T>(url)).data;

// ---------------- 0. 系统健康检测 ----------------

export const checkHealth = () => get<{ status: string; version: string }>('/health');

// ---------------- 1. 工作区与拓扑资源 ----------------

export const getWorkspaceOverview = () => get<WorkspaceOverview>('/workspace');
export const openWorkspace = async (path: string) =>
  (await put<{ success: boolean; workspace: WorkspaceOverview }>('/workspace', { path })).workspace;
export const closeWorkspace = () => post<WorkspaceOverview>('/workspace/close');
export const reindexWorkspace = () => post<ReindexResponse>('/workspace/reindex');
export const getRecentWorkspaces = () => get<string[]>('/workspace/recent');
export const removeRecentWorkspace = (path?: string, cleanInvalid?: boolean) => {
  const params: Record<string, any> = {};
  if (path) params.path = path;
  if (cleanInvalid) params.clean_invalid = true;
  return del<string[]>('/workspace/recent', params);
};

// ---------------- 2. 分支指针资源 ----------------

export const getBranches = () => get<Record<string, string>>('/branches');
export const createBranch = (name: string, baseVersion: string) =>
  post('/branches', { name, base_version: baseVersion });
export const renameBranch = (oldName: string, newName: string) =>
  patch(`/branches/${enc(oldName)}`, { new_name: newName });
export const deleteBranch = (name: string) => del(`/branches/${enc(name)}`);

// ---------------- 3. 策略版本生命周期 ----------------

export const listVersions = (branch?: string) =>
  get<VersionDetail[]>('/versions', branch ? { branch } : undefined);
export const getVersion = (id: string) => get<VersionDetail>(`/versions/${enc(id)}`);
export const updateVersionMeta = (
  id: string,
  payload: { name?: string; title?: string; summary?: string }
) => patch<VersionDetail>(`/versions/${enc(id)}`, payload);
export const createVersion = (payload: {
  name: string;
  branch: string;
  parent?: string | null;
  is_empty?: boolean;
  title: string;
  summary?: string;
}) => post<VersionDetail>('/versions', payload);
export const mergeVersions = (payload: {
  name: string;
  branch: string;
  parents: string[];
  seed_parent?: string | null;
  title: string;
  summary?: string;
}) => post<VersionDetail>('/versions/merge', payload);
export const deleteVersion = (id: string) => del(`/versions/${enc(id)}`);
export const activateVersion = (id: string) => post(`/versions/${enc(id)}/activate`);

// ---------------- 4. 业务标签管理 ----------------

export const getTags = () => get<Record<string, string>>('/tags');
export const setTag = (name: string, versionId: string, force = false) =>
  post('/tags', force ? { name, version_id: versionId, force } : { name, version_id: versionId });
export const deleteTag = (name: string) => del(`/tags/${enc(name)}`);

// ---------------- 5. 差异比对资源 ----------------

export const getDiff = (base: string, target: string, path?: string) =>
  get<DiffResponse>('/diff', path ? { base, target, path } : { base, target });

// ---------------- 6. 物理文件与流式直出 ----------------

export const getVersionFiles = async (id: string) =>
  (await get<{ files: FileNode[] }>(`/versions/${enc(id)}/files`)).files;
export const getVersionFileContent = (id: string, path: string) =>
  get<{ path: string; content: string; mime_type: string }>(`/versions/${enc(id)}/files/content`, {
    path,
  });
export function getRawFileUrl(id: string, path: string): string {
  const base = `${API_BASE}/versions/${enc(id)}/files/raw?path=${enc(path)}`;
  return currentApiToken ? `${base}&token=${enc(currentApiToken)}` : base;
}

// ---------------- 7. 极简物理锁定资源 ----------------

export const lockVersion = (id: string) => post(`/versions/${enc(id)}/lock`);
export const unlockVersion = (id: string) => del(`/versions/${enc(id)}/lock`);
export const clearAllLocks = async () =>
  (await del<{ success: boolean; cleared_locks_count: number }>('/locks')).cleared_locks_count;

// ---------------- 8. 安全回收站资源 ----------------

export const listTrash = async () => (await get<{ items: TrashItem[] }>('/trash')).items;
export const restoreTrash = (id: string) => post(`/trash/${enc(id)}/restore`);
export const purgeTrash = () => del('/trash');

// ---------------- 9. 设置与配置资源 ----------------

export const getGlobalConfig = () => get<GlobalConfig>('/config');
export const updateGlobalConfig = (payload: Partial<GlobalConfig>) => put('/config', payload);
export const getWorkspaceConfig = () =>
  get<{ workspace_name: string; metric_display?: any }>('/workspace/config');
export const updateWorkspaceConfig = (payload: {
  workspace_name?: string;
  metric_display?: any;
}) => patch('/workspace/config', payload);

// ---------------- 10. 本地目录浏览 ----------------

export const browseDirectories = (path?: string) =>
  get<BrowseDirsResponse>('/system/browse-dirs', path ? { path } : undefined);
