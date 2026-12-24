import axios from 'axios';
import {
  BrowseDirsResponse,
  DiffResponse,
  FileNode,
  GlobalConfig,
  MetricDisplayConfig,
  ReindexResponse,
  TrashItem,
  UpdateVersionRequest,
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
let previewSessionError: string | null = null;
const SESSION_TOKEN_KEY = 'cqvcs_api_token';

function safeSessionGet(): string | null {
  try {
    return window.sessionStorage?.getItem(SESSION_TOKEN_KEY) || null;
  } catch {
    return null;
  }
}

function safeSessionSet(tok: string | null): void {
  try {
    if (tok) {
      window.sessionStorage?.setItem(SESSION_TOKEN_KEY, tok);
    } else {
      window.sessionStorage?.removeItem(SESSION_TOKEN_KEY);
    }
  } catch {
    // 忽略受限环境下的 sessionStorage 异常
  }
}

export function setApiToken(token: string | null): void {
  currentApiToken = token && token.trim() ? token.trim() : null;
}

export function getApiToken(): string | null {
  return currentApiToken;
}

export function getPreviewSessionError(): string | null {
  return previewSessionError;
}

// 启动时探测鉴权 Token 并交换 HttpOnly 只读预览 Cookie（无条件剥离地址栏 ?token=，URL Token 同步写入窗口级 sessionStorage 支持生产桌面端 F5 重载）
export async function initApiAuth(): Promise<void> {
  if (typeof window === 'undefined') return;
  previewSessionError = null;
  const params = new URLSearchParams(window.location.search);
  const urlToken = params.get('token');
  // 立即从地址栏剥离 ?token=，避免残留于历史记录与 document.baseURI
  if (urlToken !== null && window.history?.replaceState) {
    params.delete('token');
    const nextSearch = params.toString();
    const cleaned = `${window.location.pathname}${nextSearch ? `?${nextSearch}` : ''}${window.location.hash}`;
    window.history.replaceState(null, '', cleaned);
  }
  const trimmedUrlToken = urlToken && urlToken.trim() ? urlToken.trim() : null;
  let token: string | null = trimmedUrlToken || safeSessionGet();
  if (trimmedUrlToken) {
    safeSessionSet(trimmedUrlToken);
  }
  // 仅在 URL 与 sessionStorage 均无 Token 时才尝试 Tauri IPC（生产桌面端使用同源 External URL，避免触发无谓 ACL 报错）
  if (!token && '__TAURI_INTERNALS__' in window) {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      const cfg = await invoke<{ port: number; token: string }>('get_api_config');
      token = cfg.token;
    } catch (err) {
      console.error('获取 Tauri API Token 失败:', err);
    }
  }
  if (!token) {
    const envToken = (import.meta as any).env?.VITE_API_TOKEN as string | undefined;
    token = envToken || null;
  }
  setApiToken(token);
  if (currentApiToken) {
    try {
      await apiClient.post('/session');
    } catch (err) {
      const detail = extractErrorMessage(err);
      previewSessionError = `预览会话 Cookie 初始化失败（图片与 HTML 产物可能无法显示）: ${detail}`;
      console.error('初始化会话 Cookie 失败:', err);
    }
  }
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
  return err?.response?.data?.error || err?.message || '未知网络或服务器错误';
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
export const getRandomVersionName = async (): Promise<string> =>
  (await get<{ name: string }>('/versions/random-name')).name;

export const getVersion = (id: string) => get<VersionDetail>(`/versions/${enc(id)}`);
export const updateVersionMeta = (id: string, payload: UpdateVersionRequest) =>
  patch<VersionDetail>(`/versions/${enc(id)}`, payload);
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
  return `${API_BASE}/versions/${enc(id)}/files/raw?path=${enc(path)}`;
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
  get<{ workspace_name: string; metric_display?: MetricDisplayConfig }>('/workspace/config');
export const updateWorkspaceConfig = (payload: {
  workspace_name?: string;
  metric_display?: MetricDisplayConfig;
}) => patch('/workspace/config', payload);

// ---------------- 10. 本地目录浏览 ----------------

export const browseDirectories = (path?: string) =>
  get<BrowseDirsResponse>('/system/browse-dirs', path ? { path } : undefined);
