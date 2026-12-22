import React, { useState, useEffect } from 'react';
import {
  X,
  Settings,
  FolderOpen,
  Sliders,
  Unlock,
  Archive,
  RotateCcw,
  Check,
  Plus,
  Trash2,
  History,
  AlertTriangle,
  LogOut,
  RefreshCw,
  SlidersHorizontal,
} from 'lucide-react';
import { useWorkspaceStore } from '../../store/workspaceStore';
import * as api from '../../api/client';
import { BackupItem, GlobalConfig, MetricDisplayConfig } from '../../types';
import { DirectoryPickerModal } from '../modals/DirectoryPickerModal';

export const SettingsModal: React.FC = () => {
  const {
    isSettingsModalOpen,
    setSettingsModalOpen,
    overview,
    openWorkspace,
    closeWorkspace,
    loadOverview,
  } = useWorkspaceStore();

  const [activeTab, setActiveTab] = useState<'workspace' | 'metrics' | 'global' | 'backups' | 'danger'>('workspace');

  // 工作区设置
  const [workspacePathInput, setWorkspacePathInput] = useState('');
  const [workspaceName, setWorkspaceName] = useState('');
  const [metricConfig, setMetricConfig] = useState<MetricDisplayConfig>({
    source_file: 'artifacts/metrics.yaml',
    fields: [],
  });
  const [newProfileKey, setNewProfileKey] = useState('');

  // 全局设置
  const [globalConfig, setGlobalConfig] = useState<GlobalConfig>({
    recent_workspaces: [],
    editor_command: 'code',
    server_port: 28888,
    theme: 'dark',
  });

  // 备份与状态
  const [backups, setBackups] = useState<BackupItem[]>([]);
  const [backupNote, setBackupNote] = useState('');
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [isSaving, setIsSaving] = useState(false);
  const [isSwitching, setIsSwitching] = useState(false);
  const [isReindexing, setIsReindexing] = useState(false);
  const [isCreatingBackup, setIsCreatingBackup] = useState(false);
  const [isPickerOpen, setIsPickerOpen] = useState(false);

  // 统一内部确认弹窗状态 (替换原生 window.confirm)
  const [confirmDialog, setConfirmDialog] = useState<{
    title: string;
    description: string;
    confirmText: string;
    danger?: boolean;
    onConfirm: () => Promise<void> | void;
  } | null>(null);

  useEffect(() => {
    if (isSettingsModalOpen) {
      setStatusMsg(null);
      setConfirmDialog(null);
      setWorkspacePathInput(overview?.workspace_path || '');
      setWorkspaceName(overview?.workspace?.workspace_name || '');

      if (overview?.workspace?.metric_display) {
        const md = overview.workspace.metric_display;
        setMetricConfig({
          source_file: md.source_file,
          fields: (md.fields || []).map((f) => ({ ...f })),
          match_key: md.match_key,
          profiles: md.profiles
            ? Object.fromEntries(
                Object.entries(md.profiles).map(([k, list]) => [k, list.map((f) => ({ ...f }))])
              )
            : undefined,
        });
      } else {
        setMetricConfig({
          source_file: 'artifacts/metrics.yaml',
          fields: [],
        });
      }
      setNewProfileKey('');

      // 加载全局配置与备份列表
      api.getGlobalConfig().then(setGlobalConfig).catch(console.error);
      api.listBackups().then(setBackups).catch(console.error);
    }
  }, [isSettingsModalOpen, overview]);

  if (!isSettingsModalOpen) return null;

  const handleSwitchWorkspace = async () => {
    const targetPath = workspacePathInput.trim();
    if (!targetPath) return;
    setIsSwitching(true);
    setStatusMsg(null);
    try {
      const newOverview = await openWorkspace(targetPath);
      setStatusMsg(`已切换工作区: ${targetPath}`);
      setWorkspaceName(newOverview?.workspace?.workspace_name || '');
    } catch (err: any) {
      setStatusMsg(`切换工作区失败: ${api.extractErrorMessage(err)}`);
    } finally {
      setIsSwitching(false);
    }
  };

  const handleCloseActiveWorkspace = async () => {
    try {
      await closeWorkspace();
      setSettingsModalOpen(false);
    } catch (err: any) {
      setStatusMsg(`关闭工作区失败: ${api.extractErrorMessage(err)}`);
    }
  };

  const handleReindexWorkspace = async () => {
    setIsReindexing(true);
    setStatusMsg(null);
    try {
      const res = await api.reindexWorkspace();
      setStatusMsg(`自愈扫描完成: 扫描 ${res.scanned_count} 个版本，自愈修复 ${res.fixed_nodes} 项`);
      await loadOverview();
    } catch (err: any) {
      setStatusMsg(`自愈失败: ${api.extractErrorMessage(err)}`);
    } finally {
      setIsReindexing(false);
    }
  };

  const handleRemoveRecent = async (path: string) => {
    try {
      const updated = await api.removeRecentWorkspace(path);
      setGlobalConfig((prev) => ({ ...prev, recent_workspaces: updated }));
      await loadOverview();
      setStatusMsg(`已从历史记录移除: ${path}`);
    } catch (err: any) {
      setStatusMsg(`移除失败: ${api.extractErrorMessage(err)}`);
    }
  };

  const handleCleanInvalidRecent = async () => {
    try {
      const updated = await api.removeRecentWorkspace(undefined, true);
      setGlobalConfig((prev) => ({ ...prev, recent_workspaces: updated }));
      await loadOverview();
      setStatusMsg('已清理所有物理失效路径');
    } catch (err: any) {
      setStatusMsg(`清理失败: ${api.extractErrorMessage(err)}`);
    }
  };

  // 归一化可选 match_key / profiles，剔除空字段行与空分组，避免脏配置写入 index.yaml
  const cleanMetricFields = (fields: MetricDisplayConfig['fields']) =>
    fields
      .map((f) => ({
        ...f,
        key: f.key.trim(),
        label: f.label.trim(),
      }))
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

  const handleSaveWorkspaceConfig = async () => {
    setIsSaving(true);
    try {
      await api.updateWorkspaceConfig({
        workspace_name: workspaceName,
        metric_display: normalizeMetricConfig(metricConfig),
      });
      setStatusMsg('工作区设置已保存');
      await loadOverview();
    } catch (err: any) {
      setStatusMsg(`保存失败: ${api.extractErrorMessage(err)}`);
    } finally {
      setIsSaving(false);
    }
  };

  const handleSaveMetricsConfig = async () => {
    setIsSaving(true);
    try {
      await api.updateWorkspaceConfig({
        workspace_name: workspaceName || undefined,
        metric_display: normalizeMetricConfig(metricConfig),
      });
      setStatusMsg('展示指标配置已保存');
      await loadOverview();
    } catch (err: any) {
      setStatusMsg(`保存失败: ${api.extractErrorMessage(err)}`);
    } finally {
      setIsSaving(false);
    }
  };

  const handleSaveGlobalConfig = async () => {
    setIsSaving(true);
    try {
      await api.updateGlobalConfig(globalConfig);
      setStatusMsg('全局偏好设置已保存');
    } catch (err: any) {
      setStatusMsg(`保存失败: ${api.extractErrorMessage(err)}`);
    } finally {
      setIsSaving(false);
    }
  };

  const triggerClearAllLocks = () => {
    setConfirmDialog({
      title: '一键清除全库锁定',
      description: '确定批量清除工作区内所有版本的 .lock 物理锁定文件吗？清除后所有版本将恢复可写与可派生状态。',
      confirmText: '确认清除全部锁定',
      danger: true,
      onConfirm: async () => {
        try {
          const count = await api.clearAllLocks();
          setStatusMsg(`已清除全库 ${count} 个版本的锁定文件`);
          await loadOverview();
        } catch (err: any) {
          setStatusMsg(`清除失败: ${api.extractErrorMessage(err)}`);
        }
      },
    });
  };

  const handleCreateBackup = async () => {
    setIsCreatingBackup(true);
    try {
      const item = await api.createBackup(backupNote.trim() || undefined);
      setBackupNote('');
      setStatusMsg(`已创建快照归档: ${item.filename}`);
      const updated = await api.listBackups();
      setBackups(updated);
    } catch (err: any) {
      setStatusMsg(`备份失败: ${api.extractErrorMessage(err)}`);
    } finally {
      setIsCreatingBackup(false);
    }
  };

  const triggerRestoreBackup = (filename: string) => {
    setConfirmDialog({
      title: '从快照还原工作区',
      description: `确定要从快照包 "${filename}" 覆盖还原工作区吗？当前所有未保存修改将被完全覆盖，请谨慎操作。`,
      confirmText: '确认还原快照',
      danger: true,
      onConfirm: async () => {
        try {
          await api.restoreBackup(filename);
          setStatusMsg(`已从 ${filename} 还原工作区`);
          await loadOverview();
        } catch (err: any) {
          setStatusMsg(`还原失败: ${api.extractErrorMessage(err)}`);
        }
      },
    });
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 select-none">
      <div className="w-full max-w-2xl bg-[#111827] border border-slate-800 rounded-xl shadow-2xl overflow-hidden flex flex-col h-[80vh] relative">
        {/* 标题栏 */}
        <div className="h-13 bg-[#161f30] border-b border-[#1e293b] px-4 flex items-center justify-between">
          <div className="flex items-center space-x-2 text-slate-100 font-semibold text-sm">
            <Settings className="w-4 h-4 text-emerald-400" />
            <span>设置中心</span>
          </div>
          <button
            onClick={() => setSettingsModalOpen(false)}
            className="p-1 text-slate-400 hover:text-slate-200 hover:bg-slate-800 rounded transition-colors"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* 导航 Tab 栏 */}
        <div className="bg-[#0b0f19] border-b border-[#1e293b] px-4 flex space-x-6 text-xs">
          <button
            onClick={() => { setActiveTab('workspace'); setStatusMsg(null); }}
            className={`py-3 font-medium border-b-2 transition-all flex items-center space-x-1.5 ${
              activeTab === 'workspace'
                ? 'border-emerald-400 text-emerald-300'
                : 'border-transparent text-slate-400 hover:text-slate-200'
            }`}
          >
            <FolderOpen className="w-3.5 h-3.5" />
            <span>工作区</span>
          </button>
          <button
            onClick={() => { setActiveTab('metrics'); setStatusMsg(null); }}
            className={`py-3 font-medium border-b-2 transition-all flex items-center space-x-1.5 ${
              activeTab === 'metrics'
                ? 'border-emerald-400 text-emerald-300'
                : 'border-transparent text-slate-400 hover:text-slate-200'
            }`}
          >
            <SlidersHorizontal className="w-3.5 h-3.5" />
            <span>展示指标</span>
          </button>
          <button
            onClick={() => { setActiveTab('global'); setStatusMsg(null); }}
            className={`py-3 font-medium border-b-2 transition-all flex items-center space-x-1.5 ${
              activeTab === 'global'
                ? 'border-emerald-400 text-emerald-300'
                : 'border-transparent text-slate-400 hover:text-slate-200'
            }`}
          >
            <Sliders className="w-3.5 h-3.5" />
            <span>偏好设置</span>
          </button>
          <button
            onClick={() => { setActiveTab('backups'); setStatusMsg(null); }}
            className={`py-3 font-medium border-b-2 transition-all flex items-center space-x-1.5 ${
              activeTab === 'backups'
                ? 'border-emerald-400 text-emerald-300'
                : 'border-transparent text-slate-400 hover:text-slate-200'
            }`}
          >
            <Archive className="w-3.5 h-3.5" />
            <span>快照归档</span>
          </button>
          <button
            onClick={() => { setActiveTab('danger'); setStatusMsg(null); }}
            className={`py-3 font-medium border-b-2 transition-all flex items-center space-x-1.5 ${
              activeTab === 'danger'
                ? 'border-rose-500 text-rose-400 font-semibold'
                : 'border-transparent text-slate-400 hover:text-rose-400/80'
            }`}
          >
            <AlertTriangle className="w-3.5 h-3.5 text-rose-400" />
            <span>危险区</span>
          </button>
        </div>

        {/* 内容区域 */}
        <div className="flex-1 overflow-y-auto p-6 space-y-4 text-xs text-slate-300">
          {statusMsg && (
            <div className="p-3 bg-emerald-950/60 border border-emerald-800/80 rounded-lg flex items-center space-x-2 text-emerald-300 font-medium">
              <Check className="w-4 h-4 flex-shrink-0" />
              <span>{statusMsg}</span>
            </div>
          )}

          {/* Tab 1: 工作区配置 */}
          {activeTab === 'workspace' && (
            <div className="space-y-5">
              {/* 当前激活状态与快捷关闭 */}
              {overview?.active ? (
                <div className="p-3.5 bg-[#0b0f19] border border-slate-800 rounded-lg flex items-center justify-between">
                  <div className="space-y-0.5 max-w-[400px]">
                    <div className="text-[10px] text-slate-400 uppercase font-semibold tracking-wider">当前工作区</div>
                    <div className="text-slate-200 font-mono text-xs truncate" title={overview.workspace_path || ''}>
                      {overview.workspace_path}
                    </div>
                  </div>
                  <div className="flex items-center space-x-2">
                    <button
                      type="button"
                      onClick={handleReindexWorkspace}
                      disabled={isReindexing}
                      className="px-2.5 py-1.5 bg-[#182234] hover:bg-slate-700 text-slate-200 hover:text-white border border-slate-700/60 rounded flex items-center space-x-1 transition-colors"
                      title="扫描物理目录并修复索引"
                    >
                      <RefreshCw className={`w-3 h-3 ${isReindexing ? 'animate-spin text-emerald-400' : ''}`} />
                      <span>{isReindexing ? '正在重建...' : '重建索引'}</span>
                    </button>
                    <button
                      type="button"
                      onClick={handleCloseActiveWorkspace}
                      className="px-2.5 py-1.5 bg-slate-800 hover:bg-rose-950/80 text-slate-300 hover:text-rose-300 border border-slate-700 hover:border-rose-800/60 rounded flex items-center space-x-1 transition-colors"
                      title="关闭当前工作区回到欢迎页"
                    >
                      <LogOut className="w-3 h-3 text-rose-400" />
                      <span>关闭工作区</span>
                    </button>
                  </div>
                </div>
              ) : (
                <div className="p-3 bg-[#0b0f19] border border-slate-800 rounded-lg text-slate-400 text-xs">
                  当前未打开工作区
                </div>
              )}

              {/* 切换工作区路径 */}
              <div className="space-y-1.5">
                <label className="text-slate-300 font-semibold flex items-center space-x-1.5">
                  <FolderOpen className="w-3.5 h-3.5 text-emerald-400" />
                  <span>打开/切换工作区</span>
                </label>
                <div className="flex space-x-2 font-mono">
                  <input
                    type="text"
                    value={workspacePathInput}
                    onChange={(e) => setWorkspacePathInput(e.target.value)}
                    placeholder="工作区绝对路径"
                    className="flex-1 bg-[#0b0f19] border border-slate-700/80 rounded px-3 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
                  />
                  <button
                    type="button"
                    onClick={() => setIsPickerOpen(true)}
                    className="px-3 py-1.5 bg-[#182234] hover:bg-slate-700 text-slate-200 hover:text-white rounded font-mono text-xs font-medium flex items-center justify-center border border-slate-700/60 transition-colors"
                    title="选择目录"
                  >
                    ...
                  </button>
                  <button
                    type="button"
                    onClick={handleSwitchWorkspace}
                    disabled={isSwitching || !workspacePathInput.trim()}
                    className="px-3.5 py-1.5 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white rounded font-sans font-medium transition-colors"
                  >
                    {isSwitching ? '正在切换...' : '打开'}
                  </button>
                </div>
              </div>

              <DirectoryPickerModal
                isOpen={isPickerOpen}
                initialPath={workspacePathInput || undefined}
                onClose={() => setIsPickerOpen(false)}
                onSelect={(selected) => setWorkspacePathInput(selected)}
              />

              {/* 工作区名称 */}
              <div className="space-y-1.5">
                <label className="text-slate-300 font-semibold">工作区名称</label>
                <input
                  type="text"
                  value={workspaceName}
                  onChange={(e) => setWorkspaceName(e.target.value)}
                  placeholder="工作区名称"
                  className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-3 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
                />
              </div>

              {/* 历史工作区管理 */}
              <div className="space-y-2 pt-3 border-t border-[#1e293b]">
                <div className="flex items-center justify-between">
                  <label className="text-slate-300 font-semibold flex items-center space-x-1.5">
                    <History className="w-3.5 h-3.5 text-emerald-400" />
                    <span>历史工作区 ({globalConfig.recent_workspaces.length})</span>
                  </label>
                  {globalConfig.recent_workspaces.length > 0 && (
                    <button
                      type="button"
                      onClick={handleCleanInvalidRecent}
                      className="text-[11px] text-slate-400 hover:text-amber-400 transition-colors"
                    >
                      清理失效路径
                    </button>
                  )}
                </div>

                <div className="space-y-1.5 max-h-40 overflow-y-auto font-mono text-xs pr-1">
                  {globalConfig.recent_workspaces.map((p) => {
                    const isCurrent =
                      p.replace(/\\/g, '/') === (overview?.workspace_path || '').replace(/\\/g, '/');
                    return (
                      <div
                        key={p}
                        className={`p-2 rounded-lg border flex items-center justify-between transition-colors ${
                          isCurrent
                            ? 'bg-emerald-950/50 border-emerald-800/60 text-emerald-300'
                            : 'bg-[#0b0f19] border-slate-800 text-slate-300 hover:border-slate-700'
                        }`}
                      >
                        <span className="truncate flex-1 pr-2" title={p}>
                          {p}
                        </span>
                        <div className="flex items-center space-x-1.5 flex-shrink-0">
                          {!isCurrent && (
                            <button
                              type="button"
                              onClick={() => {
                                setWorkspacePathInput(p);
                                openWorkspace(p);
                              }}
                              className="px-2 py-0.5 bg-slate-800 hover:bg-slate-700 text-slate-200 hover:text-white rounded text-[11px] font-sans transition-colors"
                            >
                              打开
                            </button>
                          )}
                          <button
                            type="button"
                            onClick={() => handleRemoveRecent(p)}
                            className="p-1 text-slate-500 hover:text-rose-400 hover:bg-rose-950/60 rounded transition-colors"
                            title="从历史记录移除"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      </div>
                    );
                  })}
                  {globalConfig.recent_workspaces.length === 0 && (
                    <div className="p-3 text-center text-slate-500 text-[11px]">暂无历史工作区记录</div>
                  )}
                </div>
              </div>
            </div>
          )}

          {/* Tab 2: 展示指标配置 (独立 Tab) */}
          {activeTab === 'metrics' && (
            <div className="space-y-4">
              <div className="space-y-1.5">
                <div className="flex items-center justify-between">
                  <label className="text-slate-300 font-semibold flex items-center space-x-1.5">
                    <SlidersHorizontal className="w-3.5 h-3.5 text-emerald-400" />
                    <span>展示指标</span>
                  </label>
                  <button
                    type="button"
                    onClick={() => {
                      setMetricConfig({
                        ...metricConfig,
                        fields: [
                          ...metricConfig.fields,
                          { key: '', label: '', format: 'number' },
                        ],
                      });
                    }}
                    className="text-xs text-emerald-400 hover:text-emerald-300 flex items-center space-x-1 transition-colors font-medium"
                  >
                    <Plus className="w-3.5 h-3.5" />
                    <span>添加指标</span>
                  </button>
                </div>
                <p className="text-[11px] text-slate-400">
                  配置拓扑卡片展示的关键指标来源及格式。
                </p>
              </div>

              {/* 指标文件相对路径 */}
              <div className="space-y-1">
                <label className="text-slate-400 text-[11px]">指标文件路径</label>
                <input
                  type="text"
                  value={metricConfig.source_file}
                  onChange={(e) =>
                    setMetricConfig({ ...metricConfig, source_file: e.target.value })
                  }
                  placeholder="指标文件路径"
                  className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-3 py-1.5 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
                />
              </div>

              {/* 字段列表（默认回退） */}
              <div className="space-y-2">
                <div className="text-slate-400 text-[11px]">默认字段（支持点分路径，如 a.b.c）</div>
                {metricConfig.fields.map((field, idx) => (
                  <div
                    key={idx}
                    className="flex items-center space-x-2 bg-[#0b0f19] p-2 rounded-lg border border-slate-800"
                  >
                    <input
                      type="text"
                      value={field.key}
                      onChange={(e) => {
                        const next = metricConfig.fields.map((item, i) =>
                          i === idx ? { ...item, key: e.target.value } : item
                        );
                        setMetricConfig({ ...metricConfig, fields: next });
                      }}
                      placeholder="键名 / dot.path"
                      className="flex-1 bg-[#111827] border border-slate-700/80 rounded px-2.5 py-1 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
                    />
                    <input
                      type="text"
                      value={field.label}
                      onChange={(e) => {
                        const next = metricConfig.fields.map((item, i) =>
                          i === idx ? { ...item, label: e.target.value } : item
                        );
                        setMetricConfig({ ...metricConfig, fields: next });
                      }}
                      placeholder="标签"
                      className="flex-1 bg-[#111827] border border-slate-700/80 rounded px-2.5 py-1 text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
                    />
                    <select
                      value={field.format || 'number'}
                      onChange={(e) => {
                        const next = metricConfig.fields.map((item, i) =>
                          i === idx ? { ...item, format: e.target.value } : item
                        );
                        setMetricConfig({ ...metricConfig, fields: next });
                      }}
                      className="bg-[#111827] border border-slate-700/80 rounded px-2 py-1 text-xs text-slate-300 focus:outline-none focus:border-emerald-500"
                    >
                      <option value="number">数值</option>
                      <option value="percent">百分比</option>
                      <option value="currency">金额</option>
                    </select>
                    <button
                      type="button"
                      onClick={() => {
                        const next = metricConfig.fields.filter((_, i) => i !== idx);
                        setMetricConfig({ ...metricConfig, fields: next });
                      }}
                      className="p-1 text-slate-500 hover:text-rose-400 hover:bg-rose-950/60 rounded transition-colors"
                      title="删除字段"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                ))}
                {metricConfig.fields.length === 0 && (
                  <div className="p-4 text-center text-slate-500 bg-[#0b0f19] rounded-lg border border-slate-800">
                    暂未配置默认展示指标字段
                  </div>
                )}
              </div>

              {/* 可选：按分类键路径切换字段分组 (Profiles) */}
              <div className="space-y-3 pt-3 border-t border-[#1e293b]">
                <div className="space-y-1">
                  <label className="text-slate-400 text-[11px]">分类匹配键路径（可选）</label>
                  <input
                    type="text"
                    value={metricConfig.match_key || ''}
                    onChange={(e) =>
                      setMetricConfig({ ...metricConfig, match_key: e.target.value })
                    }
                    placeholder="例如 meta.kind（未命中时回退默认字段）"
                    className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-3 py-1.5 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
                  />
                </div>

                <div className="space-y-2">
                  <div className="flex items-center space-x-2">
                    <input
                      type="text"
                      value={newProfileKey}
                      onChange={(e) => setNewProfileKey(e.target.value)}
                      placeholder="新分组匹配值"
                      className="flex-1 bg-[#0b0f19] border border-slate-700/80 rounded px-2.5 py-1 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
                    />
                    <button
                      type="button"
                      disabled={!newProfileKey.trim()}
                      onClick={() => {
                        const key = newProfileKey.trim();
                        if (
                          !key ||
                          Object.prototype.hasOwnProperty.call(metricConfig.profiles || {}, key)
                        ) {
                          return;
                        }
                        setMetricConfig({
                          ...metricConfig,
                          profiles: {
                            ...(metricConfig.profiles || {}),
                            [key]: [{ key: '', label: '', format: 'number' }],
                          },
                        });
                        setNewProfileKey('');
                      }}
                      className="px-2.5 py-1 bg-[#161f30] hover:bg-slate-700 disabled:opacity-40 text-emerald-400 border border-slate-700/80 rounded text-xs flex items-center space-x-1 transition-colors"
                    >
                      <Plus className="w-3.5 h-3.5" />
                      <span>添加分组</span>
                    </button>
                  </div>

                  {Object.entries(metricConfig.profiles || {}).map(([profileKey, fields]) => (
                    <div
                      key={profileKey}
                      className="bg-[#0b0f19] border border-slate-800 rounded-lg p-2.5 space-y-2"
                    >
                      <div className="flex items-center justify-between">
                        <span className="font-mono text-[11px] font-semibold text-emerald-300 truncate">
                          {profileKey}
                        </span>
                        <div className="flex items-center space-x-2">
                          <button
                            type="button"
                            onClick={() => {
                              setMetricConfig({
                                ...metricConfig,
                                profiles: {
                                  ...(metricConfig.profiles || {}),
                                  [profileKey]: [
                                    ...fields,
                                    { key: '', label: '', format: 'number' },
                                  ],
                                },
                              });
                            }}
                            className="text-[11px] text-emerald-400 hover:text-emerald-300 flex items-center space-x-0.5"
                          >
                            <Plus className="w-3 h-3" />
                            <span>添加字段</span>
                          </button>
                          <button
                            type="button"
                            onClick={() => {
                              const nextProfiles = { ...(metricConfig.profiles || {}) };
                              delete nextProfiles[profileKey];
                              setMetricConfig({
                                ...metricConfig,
                                profiles:
                                  Object.keys(nextProfiles).length > 0 ? nextProfiles : undefined,
                              });
                            }}
                            className="p-1 text-slate-500 hover:text-rose-400 hover:bg-rose-950/60 rounded transition-colors"
                            title="删除分组"
                          >
                            <Trash2 className="w-3 h-3" />
                          </button>
                        </div>
                      </div>

                      {fields.map((field, idx) => (
                        <div key={idx} className="flex items-center space-x-2">
                          <input
                            type="text"
                            value={field.key}
                            onChange={(e) => {
                              const nextFields = fields.map((item, i) =>
                                i === idx ? { ...item, key: e.target.value } : item
                              );
                              setMetricConfig({
                                ...metricConfig,
                                profiles: {
                                  ...(metricConfig.profiles || {}),
                                  [profileKey]: nextFields,
                                },
                              });
                            }}
                            placeholder="键名 / dot.path"
                            className="flex-1 bg-[#111827] border border-slate-700/80 rounded px-2 py-1 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
                          />
                          <input
                            type="text"
                            value={field.label}
                            onChange={(e) => {
                              const nextFields = fields.map((item, i) =>
                                i === idx ? { ...item, label: e.target.value } : item
                              );
                              setMetricConfig({
                                ...metricConfig,
                                profiles: {
                                  ...(metricConfig.profiles || {}),
                                  [profileKey]: nextFields,
                                },
                              });
                            }}
                            placeholder="标签"
                            className="flex-1 bg-[#111827] border border-slate-700/80 rounded px-2 py-1 text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
                          />
                          <select
                            value={field.format || 'number'}
                            onChange={(e) => {
                              const nextFields = fields.map((item, i) =>
                                i === idx ? { ...item, format: e.target.value } : item
                              );
                              setMetricConfig({
                                ...metricConfig,
                                profiles: {
                                  ...(metricConfig.profiles || {}),
                                  [profileKey]: nextFields,
                                },
                              });
                            }}
                            className="bg-[#111827] border border-slate-700/80 rounded px-2 py-1 text-xs text-slate-300 focus:outline-none focus:border-emerald-500"
                          >
                            <option value="number">数值</option>
                            <option value="percent">百分比</option>
                            <option value="currency">金额</option>
                          </select>
                          <button
                            type="button"
                            onClick={() => {
                              const nextFields = fields.filter((_, i) => i !== idx);
                              setMetricConfig({
                                ...metricConfig,
                                profiles: {
                                  ...(metricConfig.profiles || {}),
                                  [profileKey]: nextFields,
                                },
                              });
                            }}
                            className="p-1 text-slate-500 hover:text-rose-400 hover:bg-rose-950/60 rounded transition-colors"
                            title="删除字段"
                          >
                            <Trash2 className="w-3 h-3" />
                          </button>
                        </div>
                      ))}
                    </div>
                  ))}
                </div>
              </div>
            </div>
          )}

          {/* Tab 3: 全局偏好配置 */}
          {activeTab === 'global' && (
            <div className="space-y-4">
              <div className="space-y-1.5">
                <label className="text-slate-300 font-semibold">外部编辑器命令</label>
                <input
                  type="text"
                  value={globalConfig.editor_command}
                  onChange={(e) =>
                    setGlobalConfig({ ...globalConfig, editor_command: e.target.value })
                  }
                  placeholder="编辑器启动命令"
                  className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-3 py-1.5 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
                />
              </div>

              <div className="space-y-1.5">
                <label className="text-slate-300 font-semibold">服务端口</label>
                <input
                  type="number"
                  value={globalConfig.server_port}
                  onChange={(e) =>
                    setGlobalConfig({
                      ...globalConfig,
                      server_port: parseInt(e.target.value, 10) || 28888,
                    })
                  }
                  className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-3 py-1.5 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
                />
              </div>

              <div className="space-y-1.5">
                <label className="text-slate-300 font-semibold">界面主题</label>
                <select
                  value={globalConfig.theme}
                  onChange={(e) =>
                    setGlobalConfig({ ...globalConfig, theme: e.target.value })
                  }
                  className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-3 py-1.5 text-xs text-slate-200 focus:outline-none focus:border-emerald-500"
                >
                  <option value="dark">Dark Industrial (暗黑工业)</option>
                </select>
              </div>
            </div>
          )}

          {/* Tab 4: 灾备归档 */}
          {activeTab === 'backups' && (
            <div className="space-y-4">
              <div className="p-4 bg-[#0b0f19] border border-slate-800 rounded-lg space-y-3">
                <h4 className="font-semibold text-slate-100">创建快照归档</h4>
                <div className="flex space-x-2">
                  <input
                    type="text"
                    value={backupNote}
                    onChange={(e) => setBackupNote(e.target.value)}
                    placeholder="备份备注"
                    className="flex-1 bg-[#0b0f19] border border-slate-700/80 rounded px-3 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
                  />
                  <button
                    onClick={handleCreateBackup}
                    disabled={isCreatingBackup}
                    className="flex items-center space-x-1.5 px-4 py-1.5 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white rounded font-medium transition-colors shadow-sm active:scale-[0.98]"
                  >
                    <Archive className="w-3.5 h-3.5" />
                    <span>{isCreatingBackup ? '正在归档...' : '生成快照'}</span>
                  </button>
                </div>
              </div>

              <div className="space-y-2">
                <span className="font-semibold text-slate-300 uppercase tracking-wider text-[11px]">
                  历史快照列表 ({backups.length})
                </span>
                <div className="space-y-1.5 max-h-56 overflow-y-auto font-mono text-xs">
                  {backups.map((b) => (
                    <div
                      key={b.filename}
                      className="p-3 bg-[#0b0f19] border border-slate-800 rounded-lg flex items-center justify-between"
                    >
                      <div className="space-y-1">
                        <div className="font-semibold text-slate-200">{b.filename}</div>
                        {b.note && (
                          <div className="text-[11px] text-amber-300/80 font-sans">
                            备注: {b.note}
                          </div>
                        )}
                        <div className="text-[10px] text-slate-500">
                          {b.created_at} · {(b.size_bytes / (1024 * 1024)).toFixed(2)} MB
                        </div>
                      </div>

                      <button
                        onClick={() => triggerRestoreBackup(b.filename)}
                        className="flex items-center space-x-1 px-3 py-1.5 bg-[#182234] hover:bg-slate-700 text-slate-200 hover:text-white border border-slate-700/60 rounded-md font-sans font-medium transition-colors"
                      >
                        <RotateCcw className="w-3.5 h-3.5 text-emerald-400" />
                        <span>还原</span>
                      </button>
                    </div>
                  ))}
                  {backups.length === 0 && (
                    <div className="p-4 text-center text-slate-500">暂无历史归档快照</div>
                  )}
                </div>
              </div>
            </div>
          )}

          {/* Tab 5: 危险区 (Danger Zone) */}
          {activeTab === 'danger' && (
            <div className="space-y-4">
              <div className="border border-rose-900/60 bg-rose-950/20 rounded-xl p-4 space-y-4">
                <div className="flex items-center space-x-2 text-rose-400 font-semibold text-xs border-b border-rose-900/40 pb-2">
                  <AlertTriangle className="w-4 h-4" />
                  <span>危险操作区 (Danger Zone)</span>
                </div>

                {/* 一键清除全库锁定 */}
                <div className="flex items-center justify-between pt-1">
                  <div className="space-y-0.5 max-w-[360px]">
                    <div className="text-slate-200 font-medium">清除全库版本锁定</div>
                    <div className="text-slate-400 text-[11px]">
                      批量删除工作区内所有版本的 .lock 物理锁定文件，恢复全部版本的可写状态。
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={triggerClearAllLocks}
                    className="flex items-center space-x-1.5 px-3 py-1.5 bg-rose-950/60 hover:bg-rose-900 text-rose-300 border border-rose-800/80 rounded-lg font-medium transition-colors active:scale-[0.98] flex-shrink-0"
                  >
                    <Unlock className="w-3.5 h-3.5" />
                    <span>清除全库锁定</span>
                  </button>
                </div>
              </div>
            </div>
          )}
        </div>

        {/* 常驻底部操作栏 */}
        <div className="p-3 bg-[#161f30] border-t border-[#1e293b] flex items-center justify-end space-x-2 text-xs">
          <button
            onClick={() => setSettingsModalOpen(false)}
            className="px-4 py-1.5 bg-slate-800 hover:bg-slate-700 text-slate-300 rounded font-medium transition-colors"
          >
            关闭
          </button>
          {activeTab === 'workspace' && (
            <button
              onClick={handleSaveWorkspaceConfig}
              disabled={isSaving}
              className="px-4 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded font-medium transition-colors shadow-sm active:scale-[0.98]"
            >
              {isSaving ? '正在保存...' : '保存工作区设置'}
            </button>
          )}
          {activeTab === 'metrics' && (
            <button
              onClick={handleSaveMetricsConfig}
              disabled={isSaving}
              className="px-4 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded font-medium transition-colors shadow-sm active:scale-[0.98]"
            >
              {isSaving ? '正在保存...' : '保存指标设置'}
            </button>
          )}
          {activeTab === 'global' && (
            <button
              onClick={handleSaveGlobalConfig}
              disabled={isSaving}
              className="px-4 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded font-medium transition-colors shadow-sm active:scale-[0.98]"
            >
              {isSaving ? '正在保存...' : '保存偏好设置'}
            </button>
          )}
        </div>

        {/* 内部高品质暗黑确认弹窗 */}
        {confirmDialog && (
          <div className="absolute inset-0 bg-black/80 backdrop-blur-sm flex items-center justify-center p-6 z-50 animate-in fade-in duration-150">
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
        )}
      </div>
    </div>
  );
};
