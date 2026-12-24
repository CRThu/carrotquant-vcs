import React, { useState, useEffect } from 'react';
import {
  Settings,
  FolderOpen,
  Sliders,
  Check,
  AlertTriangle,
  SlidersHorizontal,
  Monitor,
  Sun,
  Moon,
} from 'lucide-react';
import { useWorkspaceStore } from '../../store/workspaceStore';
import * as api from '../../api/client';
import { MetricDisplayConfig } from '../../types';
import { ModalShell } from '../modals/ModalShell';
import { useEscapeCapture } from '../../hooks/useEscapeCapture';
import { WorkspaceTab } from './WorkspaceTab';
import { MetricsTab } from './MetricsTab';
import { DangerTab } from './DangerTab';
import { useTheme, ThemePreference } from '../../utils/theme';

type SettingsTabId = 'workspace' | 'metrics' | 'global' | 'danger';

const toEditableMetricConfig = (md?: MetricDisplayConfig | null): MetricDisplayConfig =>
  md
    ? {
        source_file: md.source_file,
        fields: (md.fields || []).map((f) => ({ key: f.key, label: f.label })),
        match_key: md.match_key,
        profiles: md.profiles
          ? Object.fromEntries(
              Object.entries(md.profiles).map(([k, list]) => [
                k,
                list.map((f) => ({ key: f.key, label: f.label })),
              ])
            )
          : undefined,
      }
    : { source_file: '', fields: [] };

// 仅过滤 key 与 label 均为空的占位行；显式构造字段避免透传历史遗留属性，半填行保留给后端强校验
const cleanMetricFields = (fields: MetricDisplayConfig['fields']) =>
  fields
    .map((f) => ({ key: f.key.trim(), label: f.label.trim() }))
    .filter((f) => f.key.length > 0 || f.label.length > 0);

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

const THEME_OPTIONS: { id: ThemePreference; label: string; Icon: React.FC<{ className?: string }> }[] = [
  { id: 'system', label: '跟随系统', Icon: Monitor },
  { id: 'light', label: '浅色', Icon: Sun },
  { id: 'dark', label: '深色', Icon: Moon },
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
  const { preference, setTheme } = useTheme();

  const [activeTab, setActiveTab] = useState<SettingsTabId>('workspace');
  const [workspacePathInput, setWorkspacePathInput] = useState('');
  const [workspaceName, setWorkspaceName] = useState('');
  const [metricConfig, setMetricConfig] = useState<MetricDisplayConfig>({
    source_file: '',
    fields: [],
  });
  const [newProfileKey, setNewProfileKey] = useState('');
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

    setMetricConfig(toEditableMetricConfig(overview?.workspace?.metric_display));
    setNewProfileKey('');
    // 仅在弹窗打开或工作区切换时重置表单，避免后台刷新覆盖未保存编辑
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isSettingsModalOpen, overview?.workspace_path]);

  useEscapeCapture(confirmDialog !== null, () => setConfirmDialog(null));

  if (!isSettingsModalOpen) return null;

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
      await api.removeRecentWorkspace(path);
      if (isStale()) return;
      await loadOverview();
      return `已从历史记录移除: ${path}`;
    });

  const handleCleanInvalidRecent = () =>
    runAction('清理失败', async (isStale) => {
      await api.removeRecentWorkspace(undefined, true);
      if (isStale()) return;
      await loadOverview();
      return '已清理所有物理失效路径';
    });

  const handleSaveWorkspace = (scope: 'workspace' | 'metrics', label: string) =>
    runAction(
      '保存失败',
      async (isStale) => {
        if (scope === 'workspace') {
          await api.updateWorkspaceConfig({ workspace_name: workspaceName });
          if (isStale()) return;
          await loadOverview();
          return label;
        }
        const normalized = normalizeMetricConfig(metricConfig);
        if (!normalized.source_file) {
          const hasOtherConfig =
            normalized.fields.length > 0 ||
            Boolean(normalized.match_key) ||
            Boolean(normalized.profiles) ||
            Object.keys(metricConfig.profiles || {}).length > 0;
          if (hasOtherConfig) {
            throw new Error('请填写指标文件路径，或先清空字段、匹配键与分组后再保存清空配置');
          }
          await api.updateWorkspaceConfig({ metric_display: null });
          if (isStale()) return;
          setMetricConfig({ source_file: '', fields: [] });
          setNewProfileKey('');
          await loadOverview();
          return '展示指标配置已清空';
        }
        await api.updateWorkspaceConfig({ metric_display: normalized });
        if (isStale()) return;
        await loadOverview();
        if (isStale()) return;
        const synced = useWorkspaceStore.getState().overview?.workspace?.metric_display;
        if (synced) {
          setMetricConfig(toEditableMetricConfig(synced));
        }
        return label;
      },
      'save'
    );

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
        : null;

  return (
    <ModalShell
      title="设置中心"
      icon={<Settings className="w-4 h-4 text-ink-muted" />}
      maxWidthClass="max-w-2xl"
      heightClass="max-h-[82vh]"
      onClose={() => setSettingsModalOpen(false)}
      footer={
        <div className="flex items-center justify-end space-x-2 text-xs">
          <button
            onClick={() => setSettingsModalOpen(false)}
            className="px-4 py-1.5 bg-surface hover:bg-hover text-ink-secondary border border-line rounded font-medium transition-colors"
          >
            关闭
          </button>
          {footerAction && (
            <button
              onClick={footerAction.onClick}
              disabled={busyKey === 'save' || footerAction.disabled}
              className="px-4 py-1.5 bg-accent hover:bg-accent-hover disabled:opacity-40 text-white rounded font-medium transition-colors"
            >
              {busyKey === 'save' ? '正在保存...' : footerAction.label}
            </button>
          )}
        </div>
      }
      overlay={
        confirmDialog && (
          <div className="absolute inset-0 bg-black/55 flex items-center justify-center p-6 z-50">
            <div className="w-full max-w-md bg-surface border border-danger-border rounded-xl shadow-xl p-5 space-y-4">
              <div className="flex items-start space-x-3">
                <div className="p-2 bg-danger-soft border border-danger-border rounded-lg text-danger-fg flex-shrink-0">
                  <AlertTriangle className="w-5 h-5" />
                </div>
                <div className="space-y-1">
                  <h4 className="font-semibold text-ink text-sm">{confirmDialog.title}</h4>
                  <p className="text-ink-muted text-xs leading-relaxed">{confirmDialog.description}</p>
                </div>
              </div>
              <div className="flex items-center justify-end space-x-2 pt-2 border-t border-line">
                <button
                  type="button"
                  onClick={() => setConfirmDialog(null)}
                  className="px-3.5 py-1.5 bg-surface hover:bg-hover text-ink-secondary border border-line rounded text-xs font-medium transition-colors"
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
                  className="px-3.5 py-1.5 bg-danger-fg hover:opacity-90 text-white rounded text-xs font-medium transition-opacity"
                >
                  {confirmDialog.confirmText}
                </button>
              </div>
            </div>
          </div>
        )
      }
    >
      <div className="bg-canvas border-b border-line px-4 flex space-x-6 text-xs flex-shrink-0">
        {TABS.map(({ id, label, Icon, danger }) => {
          const active = activeTab === id;
          const cls = danger
            ? active
              ? 'border-danger-fg text-danger-fg font-semibold'
              : 'border-transparent text-ink-muted hover:text-danger-fg'
            : active
              ? 'border-accent text-accent font-semibold'
              : 'border-transparent text-ink-muted hover:text-ink';
          return (
            <button
              key={id}
              onClick={() => {
                setActiveTab(id);
                setStatusMsg(null);
              }}
              className={`py-2.5 font-medium border-b-2 transition-colors flex items-center space-x-1.5 ${cls}`}
            >
              <Icon className="w-3.5 h-3.5" />
              <span>{label}</span>
            </button>
          );
        })}
      </div>

      <div className="flex-1 overflow-y-auto p-4 space-y-3 text-xs text-ink-secondary">
        {statusMsg && (
          <div
            className={`p-3 rounded-lg flex items-center space-x-2 font-medium border ${
              statusMsg.type === 'error'
                ? 'bg-danger-soft border-danger-border text-danger-fg'
                : 'bg-good-soft border-good-border text-good-fg'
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
            recentWorkspaces={overview?.recent_workspaces || []}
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
          <div className="space-y-5">
            <div className="space-y-2">
              <label className="text-ink font-semibold block">界面主题</label>
              <div className="grid grid-cols-3 gap-1.5 bg-canvas p-1 rounded-lg border border-line">
                {THEME_OPTIONS.map(({ id, label, Icon }) => {
                  const active = preference === id;
                  return (
                    <button
                      key={id}
                      type="button"
                      onClick={() => setTheme(id)}
                      className={`flex items-center justify-center gap-1.5 py-1.5 rounded-md text-xs font-medium transition-colors ${
                        active
                          ? 'bg-surface text-accent border border-line shadow-sm'
                          : 'text-ink-muted hover:text-ink border border-transparent'
                      }`}
                    >
                      <Icon className="w-3.5 h-3.5" />
                      <span>{label}</span>
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        )}

        {activeTab === 'danger' && <DangerTab onClearAllLocks={triggerClearAllLocks} />}
      </div>
    </ModalShell>
  );
};
