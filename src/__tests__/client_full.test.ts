import { describe, it, expect, vi, beforeEach } from 'vitest';
import * as client from '../api/client';

describe('API Client: Full Coverage Test Suite', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  it('extractErrorMessage extracts backend error or falls back gracefully', () => {
    expect(client.extractErrorMessage({ response: { data: { error: '自定义业务错误' } } })).toBe('自定义业务错误');
    expect(client.extractErrorMessage({ message: '网络超时' })).toBe('网络超时');
    expect(client.extractErrorMessage({})).toBe('未知网络或服务器错误');
  });

  it('covers health and workspace endpoints', async () => {
    const getSpy = vi.spyOn(client.apiClient, 'get').mockResolvedValue({ data: { status: 'ok', version: '1.0' } });
    const putSpy = vi.spyOn(client.apiClient, 'put').mockResolvedValue({ data: { success: true, workspace: { active: true } } });
    const postSpy = vi.spyOn(client.apiClient, 'post').mockResolvedValue({ data: { active: false } });
    const deleteSpy = vi.spyOn(client.apiClient, 'delete').mockResolvedValue({ data: ['D:/WS1'] });

    // 0. checkHealth
    const health = await client.checkHealth();
    expect(health.status).toBe('ok');
    expect(getSpy).toHaveBeenCalledWith('/health');

    // 1. getWorkspaceOverview
    await client.getWorkspaceOverview();
    expect(getSpy).toHaveBeenCalledWith('/workspace');

    // openWorkspace
    await client.openWorkspace('D:/Test');
    expect(putSpy).toHaveBeenCalledWith('/workspace', { path: 'D:/Test' });

    // closeWorkspace
    await client.closeWorkspace();
    expect(postSpy).toHaveBeenCalledWith('/workspace/close');

    // reindexWorkspace
    await client.reindexWorkspace();
    expect(postSpy).toHaveBeenCalledWith('/workspace/reindex');

    // getRecentWorkspaces
    await client.getRecentWorkspaces();
    expect(getSpy).toHaveBeenCalledWith('/workspace/recent');

    // removeRecentWorkspace with cleanInvalid
    await client.removeRecentWorkspace('D:/WS2', true);
    expect(deleteSpy).toHaveBeenCalledWith('/workspace/recent', {
      params: { path: 'D:/WS2', clean_invalid: true },
    });
  });

  it('covers branches and versions CRUD endpoints', async () => {
    const getSpy = vi.spyOn(client.apiClient, 'get').mockResolvedValue({ data: {} });
    const postSpy = vi.spyOn(client.apiClient, 'post').mockResolvedValue({ data: { id: 'v1' } });
    const patchSpy = vi.spyOn(client.apiClient, 'patch').mockResolvedValue({ data: {} });
    const deleteSpy = vi.spyOn(client.apiClient, 'delete').mockResolvedValue({ data: {} });

    // Branches
    await client.getBranches();
    expect(getSpy).toHaveBeenCalledWith('/branches');

    await client.createBranch('feat/rsi', 'v1');
    expect(postSpy).toHaveBeenCalledWith('/branches', { name: 'feat/rsi', base_version: 'v1' });

    await client.renameBranch('feat/rsi', 'feat/rsi_2');
    expect(patchSpy).toHaveBeenCalledWith('/branches/feat%2Frsi', { new_name: 'feat/rsi_2' });

    await client.deleteBranch('feat/rsi_2');
    expect(deleteSpy).toHaveBeenCalledWith('/branches/feat%2Frsi_2');

    // Versions
    await client.listVersions('main');
    expect(getSpy).toHaveBeenCalledWith('/versions', { params: { branch: 'main' } });

    await client.getVersion('v1');
    expect(getSpy).toHaveBeenCalledWith('/versions/v1');

    await client.updateVersionMeta('v1', { title: 'New Title' });
    expect(patchSpy).toHaveBeenCalledWith('/versions/v1', { title: 'New Title' });

    await client.createVersion({
      dir: 'dir_b',
      branch: 'main',
      parent: 'v1',
      title: 'V2',
    });
    expect(postSpy).toHaveBeenCalledWith('/versions', expect.objectContaining({ dir: 'dir_b' }));

    await client.mergeVersions({
      dir: 'dir_c',
      branch: 'main',
      parents: ['v1', 'v2'],
      title: 'V3',
    });
    expect(postSpy).toHaveBeenCalledWith('/versions/merge', expect.objectContaining({ dir: 'dir_c' }));

    await client.deleteVersion('v1');
    expect(deleteSpy).toHaveBeenCalledWith('/versions/v1');
    await client.deleteVersion('v1', '');
    expect(deleteSpy).toHaveBeenCalledWith('/versions/v1', { params: { head: '' } });
    await client.deleteVersion('v1', 'v2');
    expect(deleteSpy).toHaveBeenCalledWith('/versions/v1', { params: { head: 'v2' } });

    await client.removeRecentWorkspace('');
    expect(deleteSpy).toHaveBeenCalledWith('/workspace/recent', { params: { path: '' } });

    await client.activateVersion('v1');
    expect(postSpy).toHaveBeenCalledWith('/versions/v1/activate');
  });

  it('covers tags, diff, files, locks, trash, config and system endpoints', async () => {
    const getSpy = vi.spyOn(client.apiClient, 'get').mockResolvedValue({
      data: {
        files: [],
        cleared_locks_count: 3,
        items: [],
      },
    });
    const postSpy = vi.spyOn(client.apiClient, 'post').mockResolvedValue({ data: {} });
    const patchSpy = vi.spyOn(client.apiClient, 'patch').mockResolvedValue({ data: {} });
    const deleteSpy = vi.spyOn(client.apiClient, 'delete').mockResolvedValue({
      data: { cleared_locks_count: 3 },
    });

    // Tags
    await client.getTags();
    await client.setTag('prod', 'v1');
    await client.deleteTag('prod');
    expect(postSpy).toHaveBeenCalledWith('/tags', { name: 'prod', version_id: 'v1' });
    expect(deleteSpy).toHaveBeenCalledWith('/tags/prod');

    // Diff
    await client.getDiff('v1', 'v2', 'src/strategy.py');
    expect(getSpy).toHaveBeenCalledWith('/diff', {
      params: { base: 'v1', target: 'v2', path: 'src/strategy.py' },
    });

    // Files
    await client.getVersionFiles('v1');
    expect(getSpy).toHaveBeenCalledWith('/versions/v1/files');

    await client.getVersionFileContent('v1', 'src/strategy.py');
    expect(getSpy).toHaveBeenCalledWith('/versions/v1/files/content', {
      params: { path: 'src/strategy.py' },
    });

    const rawUrl = client.getRawFileUrl('v1', 'artifacts/curve.png');
    expect(rawUrl).toContain('/versions/v1/files/raw?path=artifacts%2Fcurve.png');

    client.setApiToken('secret_tok_123');
    expect(client.getApiToken()).toBe('secret_tok_123');
    // /files/raw 改走 HttpOnly Cookie，URL 严禁拼接 ?token=
    expect(client.getRawFileUrl('v1', 'artifacts/curve.png')).not.toContain('token=');
    client.setApiToken(null);

    // Locks
    await client.lockVersion('v1');
    expect(postSpy).toHaveBeenCalledWith('/versions/v1/lock');
    await client.unlockVersion('v1');
    expect(deleteSpy).toHaveBeenCalledWith('/versions/v1/lock');
    const cleared = await client.clearAllLocks();
    expect(cleared).toBe(3);
    expect(deleteSpy).toHaveBeenCalledWith('/locks');

    // Trash
    await client.listTrash();
    await client.restoreTrash('v1');
    await client.purgeTrash();
    expect(postSpy).toHaveBeenCalledWith('/trash/v1/restore');
    expect(deleteSpy).toHaveBeenCalledWith('/trash');

    // Config
    await client.getWorkspaceConfig();
    await client.updateWorkspaceConfig({ name: 'New WS' });
    expect(patchSpy).toHaveBeenCalledWith('/workspace/config', { name: 'New WS' });

    // System directory browser
    await client.browseDirectories('C:/Users');
    expect(getSpy).toHaveBeenCalledWith('/system/browse-dirs', { params: { path: 'C:/Users' } });
  });

  it('covers initApiAuth token discovery (URL query stripped + session cookie + Tauri fallback) and request interceptor', async () => {
    const origSearch = window.location.search;
    const postSpy = vi.spyOn(client.apiClient, 'post').mockResolvedValue({ data: { success: true } });
    window.history.replaceState({}, '', '/?token=url_secret_tok');
    await client.initApiAuth();
    expect(client.getApiToken()).toBe('url_secret_tok');
    expect(window.location.search).toBe('');
    expect(postSpy).toHaveBeenCalledWith('/session');

    // 验证请求拦截器注入 Authorization Bearer 头
    const handler = (client.apiClient.interceptors.request as any).handlers[0].fulfilled;
    const reqCfg = handler({ headers: {} });
    expect(reqCfg.headers.Authorization).toBe('Bearer url_secret_tok');

    // 验证 URL 已有 Token 时（生产桌面端模式）跳过 Tauri IPC 调用，不产生 ACL 报错
    window.history.replaceState({}, '', '/?token=url_secret_tok');
    const consoleSpy = vi.spyOn(console, 'error').mockImplementation(() => {});
    (window as any).__TAURI_INTERNALS__ = {};
    await client.initApiAuth();
    expect(consoleSpy).not.toHaveBeenCalled();
    expect(client.getApiToken()).toBe('url_secret_tok');
    expect(window.location.search).toBe('');

    // 验证无 URL/sessionStorage Token 时（tauri dev 模式）invoke 失败安全降级
    window.sessionStorage.clear();
    client.setApiToken(null);
    await client.initApiAuth();
    expect(consoleSpy).toHaveBeenCalled();
    delete (window as any).__TAURI_INTERNALS__;

    // 验证 /session 失败时暴露可读错误提示
    postSpy.mockRejectedValueOnce(new Error('session down'));
    window.history.replaceState({}, '', '/?token=url_secret_tok');
    await client.initApiAuth();
    expect(client.getPreviewSessionError()).toContain('预览会话 Cookie 初始化失败');
    postSpy.mockResolvedValue({ data: { success: true } });

    // 验证 URL 已剥离后模拟 F5 重载仍可从 sessionStorage 恢复 Token
    client.setApiToken(null);
    await client.initApiAuth();
    expect(client.getApiToken()).toBe('url_secret_tok');
    expect(client.getPreviewSessionError()).toBeNull();

    window.sessionStorage.clear();
    window.history.replaceState({}, '', origSearch || '/');
    client.setApiToken(null);
  });
});
