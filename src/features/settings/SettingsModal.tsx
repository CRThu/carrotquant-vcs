import React, { useState, useEffect, useRef } from 'react';
import {
  Settings,
  FolderOpen,
  Sliders,
  Check,
  AlertTriangle,
  SlidersHorizontal,
} from 'lucide-react';
import { useWorkspaceStore } from '../../store/workspaceStore';
import * as api from '../../api/client';
import { GlobalConfig, MetricDisplayConfig } from '../../types';
import { ModalShell } from '../modals/ModalShell';
import { useEscapeCapture } from '../../hooks/useEscapeCapture';
import { WorkspaceTab } from './WorkspaceTab';
import { MetricsTab } from './MetricsTab';
import { DangerTab } from './DangerTab';

type SettingsTabId = 'workspace' | 'metrics' | 'global' | 'danger';

const cleanMetricFields = (fields: MetricDisplayConfig['fields']) =>
  fields
    .map((f) => ({ ...f, key: f.key.trim(), label: f.label.trim() }))
    .filter((f) => f.key.length > 0);

const normalizeMetricConfig = (cfg: MetricDisplayConfig): MetricDisplayConfig => {
  const trimmedMatch = cfg.match_key?.trim();
  const profileEntries = Object.entries(cfg.profiles || {})
    .map(([k, list]) => [k, cleanMetricFields(list)] as const)
    .filter(([, list]) => list.length > 0);
  return {
    source_file: cfg.source_file.trim(),
    fields: cleanMetricFields(cfg.fields),
    ...(trimmedMatch ? { match_key: trimmedMatch } : {}),
    ...(profileEntries.length > 0 ? { profiles: Object.fromEntries(profileEntries) } : {}),
  };
};

const TABS: { id: SettingsTabId; label: string; Icon: React.FC<{ className?: string }>; danger?: boolean }[] = [
  { id: 'workspace', label: '工作区', Icon: FolderOpen },
  { id: 'metrics', label: '展示指标', Icon: SlidersHorizontal },
  { id: 'global', label: '偏好设置', Icon: Sliders },
  { id: 'danger', label: '危险区', Icon: AlertTriangle, danger: true },
];

export const SettingsModal: React.FC = () => {
  const {
    isSettingsModalOpen,
    setSettingsModalOpen,
    overview,
    openWorkspace,
    closeWorkspace,
    loadOverview,
  } = useWorkspaceStore();

  const [activeTab, setActiveTab] = useState<SettingsTabId>('workspace');
  const [workspacePathInput, setWorkspacePathInput] = useState('');
  const [workspaceName, setWorkspaceName] = useState('');
  const [metricConfig, setMetricConfig] = useState<MetricDisplayConfig>({
    source_file: 'artifacts/metrics.yaml',
    fields: [],
  });
  const [newProfileKey, setNewProfileKey] = useState('');
  const [globalConfig, setGlobalConfig] = useState<GlobalConfig>({
    recent_workspaces: [],
    server_port: 28888,
  });
  const [globalConfigLoaded, setGlobalConfigLoaded] = useState(false);
  const globalConfigSeqRef = useRef(0);
  const [statusMsg, setStatusMsg] = useState<{ type: 'success' | 'error'; text: string } | null>(null);
  const [busyKey, setBusyKey] = useState<'save' | 'switch' | 'reindex' | null>(null);
  const [isPickerOpen, setIsPickerOpen] = useState(false);
  const [confirmDialog, setConfirmDialog] = useState<{
    title: string;
    description: string;
    confirmText: string;
    onConfirm: () => Promise<void> | void;
  } | null>(null);

  useEffect(() => {
    if (!isSettingsModalOpen) return;
    setBusyKey(null);
    setStatusMsg(null);
    setConfirmDialog(null);
    setWorkspacePathInput(overview?.workspace_path || '');
    setWorkspaceName(overview?.workspace?.workspace_name || '');

    const md = overview?.workspace?.metric_display;
    setMetricConfig(
      md
        ? {
            source_file: md.source_file,
            fields: (md.fields || []).map((f) => ({ ...f })),
            match_key: md.match_key,
            profiles: md.profiles
              ? Object.fromEntries(
                  Object.entries(md.profiles).map(([k, list]) => [k, list.map((f) => ({ ...f }))])
                )
              : undefined,
          }
        : { source_file: 'artifacts/metrics.yaml', fields: [] }
    );
    setNewProfileKey('');

    setGlobalConfigLoaded(false);
    const reqSeq = ++globalConfigSeqRef.current;
    api
      .getGlobalConfig()
      .then((cfg) => {
        if (reqSeq !== globalConfigSeqRef.current) return;
        setGlobalConfig(cfg);
        setGlobalConfigLoaded(true);
      })
      .catch((err: any) => {
        if (reqSeq !== globalConfigSeqRef.current) return;
        setStatusMsg({
          type: 'error',
          text: `加载全局配置失败: ${api.extractErrorMessage(err)}`,
        });
      });
    // 仅在弹窗打开或工作区切换时重置表单，避免后台刷新覆盖未保存编辑
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isSettingsModalOpen, overview?.workspace_path]);

  useEscapeCapture(confirmDialog !== null, () => setConfirmDialog(null));

  if (!isSettingsModalOpen) return null;

  // 统一收口异步操作的状态提示、错误处理与 loading 状态（附带 sessionEpoch 守卫）
  const runAction = async (
    errPrefix: string,
    fn: (isStale: () => boolean) => Promise<string | void>,
    loadingKey?: 'save' | 'switch' | 'reindex'
  ) => {
    const epoch = useWorkspaceStore.getState().sessionEpoch;
    const isStale = () => useWorkspaceStore.getState().sessionEpoch !== epoch;
    if (loadingKey) setBusyKey(loadingKey);
    setStatusMsg(null);
    try {
      const msg = await fn(isStale);
      if (msg && !isStale()) setStatusMsg({ type: 'success', text: msg });
    } catch (err: any) {
      if (!isStale()) {
        setStatusMsg({ type: 'error', text: `${errPrefix}: ${api.extractErrorMessage(err)}` });
      }
    } finally {
      if (loadingKey && !isStale()) setBusyKey(null);
    }
  };

  const handleSwitchWorkspace = async () => {
    const targetPath = workspacePathInput.trim();
    if (!targetPath) return;
    setBusyKey('switch');
    setStatusMsg(null);
    try {
      // openWorkspace 自身会递增 sessionEpoch 并关闭弹窗，不走 runAction 的 stale 跳过以免卡死 busyKey
      const newOverview = await openWorkspace(targetPath);
      if (newOverview) {
        setWorkspaceName(newOverview.workspace?.workspace_name || '');
      }
    } catch (err: any) {
      setStatusMsg({ type: 'error', text: `切换工作区失败: ${api.extractErrorMessage(err)}` });
    } finally {
      setBusyKey(null);
    }
  };

  const handleCloseActiveWorkspace = () =>
    runAction('关闭工作区失败', async () => {
      await closeWorkspace();
    });

  const handleReindexWorkspace = () =>
    runAction(
      '自愈失败',
      async (isStale) => {
        const res = await api.reindexWorkspace();
        if (isStale()) return;
        await loadOverview();
        return `自愈扫描完成: 扫描 ${res.scanned_count} 个版本，自愈修复 ${res.fixed_nodes} 项`;
      },
      'reindex'
    );

  const handleRemoveRecent = (path: string) =>
    runAction('移除失败', async (isStale) => {
      const updated = await api.removeRecentWorkspace(path);
      if (isStale()) return;
      setGlobalConfig((prev) => ({ ...prev, recent_workspaces: updated }));
      await loadOverview();
      return `已从历史记录移除: ${path}`;
    });

  const handleCleanInvalidRecent = () =>
    runAction('清理失败', async (isStale) => {
      const updated = await api.removeRecentWorkspace(undefined, true);
      if (isStale()) return;
      setGlobalConfig((prev) => ({ ...prev, recent_workspaces: updated }));
      await loadOverview();
      return '已清理所有物理失效路径';
    });

  const handleSaveWorkspace = (scope: 'workspace' | 'metrics', label: string) =>
    runAction(
      '保存失败',
      async (isStale) => {
        // 仅提交当前 Tab 负责的配置块，避免静默写入未配置的默认 metric_display 或未保存的 workspaceName
        await api.updateWorkspaceConfig(
          scope === 'workspace'
            ? { workspace_name: workspaceName }
            : { metric_display: normalizeMetricConfig(metricConfig) }
        );
        if (isStale()) return;
        await loadOverview();
        return label;
      },
      'save'
    );

  const handleSaveGlobalConfig = () => {
    if (!globalConfigLoaded) {
      setStatusMsg({
        type: 'error',
        text: '全局配置尚未成功加载，已阻止保存以避免覆盖现有配置',
      });
      return;
    }
    const port = Number(globalConfig.server_port);
    if (!Number.isInteger(port) || port < 1 || port > 65535) {
      setStatusMsg({
        type: 'error',
        text: '服务端口必须为 1 到 65535 之间的整数',
      });
      return;
    }
    return runAction(
      '保存失败',
      async () => {
        await api.updateGlobalConfig({ ...globalConfig, server_port: port });
        return '全局偏好设置已保存';
      },
      'save'
    );
  };

  const triggerClearAllLocks = () => {
    setConfirmDialog({
      title: '一键清除全库锁定',
      description: '确定批量清除工作区内所有版本的 .lock 物理锁定文件吗？清除后所有版本将恢复可写与可派生状态。',
      confirmText: '确认清除全部锁定',
      onConfirm: () =>
        runAction(
          '清除失败',
          async (isStale) => {
            const count = await api.clearAllLocks();
            if (isStale()) return;
            await loadOverview();
            return `已清除全库 ${count} 个版本的锁定文件`;
          },
          'reindex'
        ),
    });
  };

  const footerAction =
    activeTab === 'workspace'
      ? {
          label: '保存工作区设置',
          disabled: !overview?.active,
          onClick: () => handleSaveWorkspace('workspace', '工作区设置已保存'),
        }
      : activeTab === 'metrics'
        ? {
            label: '保存指标设置',
            disabled: !overview?.active,
            onClick: () => handleSaveWorkspace('metrics', '展示指标配置已保存'),
          }
        : activeTab === 'global'
          ? {
              label: '保存偏好设置',
              disabled: false,
              onClick: handleSaveGlobalConfig,
            }
          : null;

  return (
    <ModalShell
      title="设置中心"
      icon={<Settings className="w-4 h-4 text-emerald-400" />}
      maxWidthClass="max-w-2xl"
      heightClass="h-[80vh]"
      onClose={() => setSettingsModalOpen(false)}
      footer={
        <div className="flex items-center justify-end space-x-2 text-xs">
          <button
            onClick={() => setSettingsModalOpen(false)}
            className="px-4 py-1.5 bg-slate-800 hover:bg-slate-700 text-slate-300 rounded font-medium transition-colors"
          >
            关闭
          </button>
          {footerAction && (
            <button
              onClick={footerAction.onClick}
              disabled={busyKey === 'save' || footerAction.disabled}
              className="px-4 py-1.5 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 disabled:hover:bg-emerald-600 text-white rounded font-medium transition-colors shadow-sm active:scale-[0.98]"
            >
              {busyKey === 'save' ? '正在保存...' : footerAction.label}
            </button>
          )}
        </div>
      }
      overlay={
        confirmDialog && (
          <div className="absolute inset-0 bg-black/80 backdrop-blur-sm flex items-center justify-center p-6 z-50">
            <div className="w-full max-w-md bg-[#161f30] border border-rose-900/80 rounded-xl shadow-2xl p-5 space-y-4">
              <div className="flex items-start space-x-3">
                <div className="p-2 bg-rose-950/80 border border-rose-800/80 rounded-lg text-rose-400 flex-shrink-0">
                  <AlertTriangle className="w-5 h-5" />
                </div>
                <div className="space-y-1">
                  <h4 className="font-semibold text-slate-100 text-sm">{confirmDialog.title}</h4>
                  <p className="text-slate-400 text-xs leading-relaxed">{confirmDialog.description}</p>
                </div>
              </div>
              <div className="flex items-center justify-end space-x-2 pt-2 border-t border-slate-800">
                <button
                  type="button"
                  onClick={() => setConfirmDialog(null)}
                  className="px-3.5 py-1.5 bg-slate-800 hover:bg-slate-700 text-slate-300 rounded text-xs font-medium transition-colors"
                >
                  取消
                </button>
                <button
                  type="button"
                  onClick={async () => {
                    const action = confirmDialog.onConfirm;
                    setConfirmDialog(null);
                    await action();
                  }}
                  className="px-3.5 py-1.5 bg-rose-600 hover:bg-rose-500 text-white rounded text-xs font-medium transition-colors shadow-sm active:scale-[0.98]"
                >
                  {confirmDialog.confirmText}
                </button>
              </div>
            </div>
          </div>
        )
      }
    >
      <div className="bg-[#0b0f19] border-b border-[#1e293b] px-4 flex space-x-6 text-xs flex-shrink-0">
        {TABS.map(({ id, label, Icon, danger }) => {
          const active = activeTab === id;
          const cls = danger
            ? active
              ? 'border-rose-500 text-rose-400 font-semibold'
              : 'border-transparent text-slate-400 hover:text-rose-400/80'
            : active
              ? 'border-emerald-400 text-emerald-300'
              : 'border-transparent text-slate-400 hover:text-slate-200';
          return (
            <button
              key={id}
              onClick={() => {
                setActiveTab(id);
                setStatusMsg(null);
              }}
              className={`py-3 font-medium border-b-2 transition-all flex items-center space-x-1.5 ${cls}`}
            >
              <Icon className={`w-3.5 h-3.5 ${danger ? 'text-rose-400' : ''}`} />
              <span>{label}</span>
            </button>
          );
        })}
      </div>

      <div className="flex-1 overflow-y-auto p-6 space-y-4 text-xs text-slate-300">
        {statusMsg && (
          <div
            className={`p-3 rounded-lg flex items-center space-x-2 font-medium border ${
              statusMsg.type === 'error'
                ? 'bg-rose-950/60 border-rose-800/80 text-rose-300'
                : 'bg-emerald-950/60 border-emerald-800/80 text-emerald-300'
            }`}
          >
            {statusMsg.type === 'error' ? (
              <AlertTriangle className="w-4 h-4 flex-shrink-0" />
            ) : (
              <Check className="w-4 h-4 flex-shrink-0" />
            )}
            <span>{statusMsg.text}</span>
          </div>
        )}

        {activeTab === 'workspace' && (
          <WorkspaceTab
            overview={overview}
            workspacePathInput={workspacePathInput}
            setWorkspacePathInput={setWorkspacePathInput}
            workspaceName={workspaceName}
            setWorkspaceName={setWorkspaceName}
            recentWorkspaces={globalConfig.recent_workspaces}
            isSwitching={busyKey === 'switch'}
            isReindexing={busyKey === 'reindex'}
            isPickerOpen={isPickerOpen}
            setIsPickerOpen={setIsPickerOpen}
            onSwitchWorkspace={handleSwitchWorkspace}
            onOpenRecent={(p) =>
              runAction(
                '切换工作区失败',
                async () => {
                  await openWorkspace(p);
                  setWorkspacePathInput(p);
                  return '已切换工作区';
                },
                'switch'
              )
            }
            onRemoveRecent={handleRemoveRecent}
            onCleanInvalidRecent={handleCleanInvalidRecent}
            onReindex={handleReindexWorkspace}
            onCloseWorkspace={handleCloseActiveWorkspace}
          />
        )}

        {activeTab === 'metrics' && (
          <MetricsTab
            metricConfig={metricConfig}
            setMetricConfig={setMetricConfig}
            newProfileKey={newProfileKey}
            setNewProfileKey={setNewProfileKey}
          />
        )}

        {activeTab === 'global' && (
          <div className="space-y-4">
            <div className="space-y-1.5">
              <label className="text-slate-300 font-semibold">服务端口</label>
              <input
                type="number"
                min={1}
                max={65535}
                value={globalConfig.server_port}
                onChange={(e) =>
                  setGlobalConfig({
                    ...globalConfig,
                    server_port: e.target.value === '' ? 0 : parseInt(e.target.value, 10) || 0,
                  })
                }
                className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-3 py-1.5 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
              />
            </div>
          </div>
        )}

        {activeTab === 'danger' && <DangerTab onClearAllLocks={triggerClearAllLocks} />}
      </div>
    </ModalShell>
  );
};
