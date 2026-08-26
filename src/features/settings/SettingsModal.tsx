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
} from 'lucide-react';
import { useWorkspaceStore } from '../../store/workspaceStore';
import * as api from '../../api/client';
import { BackupItem, GlobalConfig, MetricDisplayConfig } from '../../types';

export const SettingsModal: React.FC = () => {
  const {
    isSettingsModalOpen,
    setSettingsModalOpen,
    overview,
    openWorkspace,
    loadOverview,
  } = useWorkspaceStore();

  const [activeTab, setActiveTab] = useState<'workspace' | 'global' | 'backups' | 'locks'>('workspace');

  // 工作区设置
  const [workspacePathInput, setWorkspacePathInput] = useState('');
  const [workspaceName, setWorkspaceName] = useState('');
  const [metricConfig, setMetricConfig] = useState<MetricDisplayConfig>({
    source_file: 'artifacts/metrics.yaml',
    fields: [],
  });

  // 全局设置
  const [globalConfig, setGlobalConfig] = useState<GlobalConfig>({
    recent_workspaces: [],
    default_workspace: null,
    editor_command: 'code',
    server_port: 28888,
    theme: 'dark',
  });

  // 备份
  const [backups, setBackups] = useState<BackupItem[]>([]);
  const [backupNote, setBackupNote] = useState('');
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  useEffect(() => {
    if (isSettingsModalOpen) {
      setStatusMsg(null);
      setWorkspacePathInput(overview?.workspace_path || '');
      setWorkspaceName(overview?.workspace?.workspace_name || '');

      if (overview?.workspace?.metric_display) {
        setMetricConfig(overview.workspace.metric_display);
      }

      // 加载全局配置与备份列表
      api.getGlobalConfig().then(setGlobalConfig).catch(console.error);
      api.listBackups().then(setBackups).catch(console.error);
    }
  }, [isSettingsModalOpen, overview]);

  if (!isSettingsModalOpen) return null;

  const handleSaveWorkspaceConfig = async () => {
    try {
      await api.updateWorkspaceConfig({
        workspace_name: workspaceName,
        metric_display: metricConfig,
      });
      setStatusMsg('工作区配置已成功更新');
      await loadOverview();
    } catch (err: any) {
      alert(`保存失败: ${api.extractErrorMessage(err)}`);
    }
  };

  const handleSaveGlobalConfig = async () => {
    try {
      await api.updateGlobalConfig(globalConfig);
      setStatusMsg('全局配置已成功保存');
    } catch (err: any) {
      alert(`保存失败: ${api.extractErrorMessage(err)}`);
    }
  };

  const handleClearAllLocks = async () => {
    if (!confirm('确定批量清除全库所有策略的 .lock 锁定文件吗？')) return;
    try {
      const count = await api.clearAllLocks();
      setStatusMsg(`已成功清除全库 ${count} 个版本的锁定标识`);
      await loadOverview();
    } catch (err: any) {
      alert(`清除失败: ${api.extractErrorMessage(err)}`);
    }
  };

  const handleCreateBackup = async () => {
    try {
      const item = await api.createBackup(backupNote.trim() || undefined);
      setBackupNote('');
      setStatusMsg(`已成功创建灾备备份包: ${item.filename}`);
      const updated = await api.listBackups();
      setBackups(updated);
    } catch (err: any) {
      alert(`备份失败: ${api.extractErrorMessage(err)}`);
    }
  };

  const handleRestoreBackup = async (filename: string) => {
    if (!confirm(`确定要从备份包 "${filename}" 还原吗？当前未保存的修改将被覆盖！`)) return;
    try {
      await api.restoreBackup(filename);
      setStatusMsg(`已成功从 ${filename} 还原工作区`);
      await loadOverview();
    } catch (err: any) {
      alert(`还原失败: ${api.extractErrorMessage(err)}`);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4 select-none">
      <div className="w-full max-w-2xl bg-[#111827] border border-[#1e293b] rounded-xl shadow-2xl overflow-hidden flex flex-col h-[75vh]">
        {/* 标题栏 */}
        <div className="h-12 bg-[#182234] border-b border-[#1e293b] px-4 flex items-center justify-between">
          <div className="flex items-center space-x-2 text-slate-100 font-semibold text-sm">
            <Settings className="w-4 h-4 text-emerald-400" />
            <span>设置与配置中心</span>
          </div>
          <button
            onClick={() => setSettingsModalOpen(false)}
            className="p-1 text-slate-400 hover:text-slate-200 hover:bg-slate-700/60 rounded"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* 导航 Tab 栏 */}
        <div className="bg-[#0b0f19] border-b border-[#1e293b] px-4 flex space-x-4 text-xs">
          <button
            onClick={() => setActiveTab('workspace')}
            className={`py-3 font-medium border-b-2 transition-colors ${
              activeTab === 'workspace'
                ? 'border-emerald-400 text-emerald-300'
                : 'border-transparent text-slate-400 hover:text-slate-200'
            }`}
          >
            工作区配置 (Workspace)
          </button>
          <button
            onClick={() => setActiveTab('global')}
            className={`py-3 font-medium border-b-2 transition-colors ${
              activeTab === 'global'
                ? 'border-emerald-400 text-emerald-300'
                : 'border-transparent text-slate-400 hover:text-slate-200'
            }`}
          >
            软件偏好 (Global)
          </button>
          <button
            onClick={() => setActiveTab('backups')}
            className={`py-3 font-medium border-b-2 transition-colors ${
              activeTab === 'backups'
                ? 'border-emerald-400 text-emerald-300'
                : 'border-transparent text-slate-400 hover:text-slate-200'
            }`}
          >
            灾备归档 (.backup/)
          </button>
          <button
            onClick={() => setActiveTab('locks')}
            className={`py-3 font-medium border-b-2 transition-colors ${
              activeTab === 'locks'
                ? 'border-emerald-400 text-emerald-300'
                : 'border-transparent text-slate-400 hover:text-slate-200'
            }`}
          >
            锁定管理 (.lock)
          </button>
        </div>

        {/* 内容区域 */}
        <div className="flex-1 overflow-y-auto p-6 space-y-4 text-xs text-slate-300">
          {statusMsg && (
            <div className="p-3 bg-emerald-950/60 border border-emerald-800/80 rounded flex items-center space-x-2 text-emerald-300 font-medium">
              <Check className="w-4 h-4 flex-shrink-0" />
              <span>{statusMsg}</span>
            </div>
          )}

          {/* Tab 1: 工作区配置 */}
          {activeTab === 'workspace' && (
            <div className="space-y-5">
              {/* 切换工作区路径 */}
              <div className="space-y-1.5">
                <label className="text-slate-300 font-semibold flex items-center space-x-1.5">
                  <FolderOpen className="w-3.5 h-3.5 text-emerald-400" />
                  <span>当前物理工作区路径</span>
                </label>
                <div className="flex space-x-2 font-mono">
                  <input
                    type="text"
                    value={workspacePathInput}
                    onChange={(e) => setWorkspacePathInput(e.target.value)}
                    className="flex-1 bg-[#0b0f19] border border-slate-700 rounded px-3 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
                  />
                  <button
                    onClick={() => openWorkspace(workspacePathInput.trim())}
                    className="px-3 py-1.5 bg-slate-800 hover:bg-slate-700 text-slate-200 rounded font-medium transition-colors"
                  >
                    切换
                  </button>
                </div>
              </div>

              {/* 工作区名称 */}
              <div className="space-y-1.5">
                <label className="text-slate-300 font-semibold">工作区名称 (Workspace Name)</label>
                <input
                  type="text"
                  value={workspaceName}
                  onChange={(e) => setWorkspaceName(e.target.value)}
                  className="w-full bg-[#0b0f19] border border-slate-700 rounded px-3 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
                />
              </div>

              {/* 指标展示配置 */}
              <div className="space-y-3 pt-2 border-t border-[#1e293b]">
                <div className="flex items-center justify-between">
                  <label className="text-slate-300 font-semibold flex items-center space-x-1.5">
                    <Sliders className="w-3.5 h-3.5 text-sky-400" />
                    <span>指标卡片展示配置 (metric_display)</span>
                  </label>
                  <button
                    type="button"
                    onClick={() => {
                      setMetricConfig({
                        ...metricConfig,
                        fields: [
                          ...metricConfig.fields,
                          { key: 'total_return', label: 'Return', format: 'percent' },
                        ],
                      });
                    }}
                    className="flex items-center space-x-1 text-emerald-400 hover:text-emerald-300 font-medium"
                  >
                    <Plus className="w-3 h-3" />
                    <span>添加指标字段</span>
                  </button>
                </div>

                <div className="space-y-1">
                  <span className="text-[11px] text-slate-400">指标来源文件路径 (从策略内提取)</span>
                  <input
                    type="text"
                    value={metricConfig.source_file}
                    onChange={(e) =>
                      setMetricConfig({ ...metricConfig, source_file: e.target.value })
                    }
                    placeholder="artifacts/metrics.yaml"
                    className="w-full bg-[#0b0f19] border border-slate-700 rounded px-3 py-1.5 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
                  />
                </div>

                {/* 字段列表 */}
                <div className="space-y-2 font-mono text-xs">
                  {metricConfig.fields.map((field, idx) => (
                    <div
                      key={idx}
                      className="flex items-center space-x-2 bg-[#0b0f19] p-2 rounded border border-[#1e293b]"
                    >
                      <input
                        type="text"
                        value={field.key}
                        onChange={(e) => {
                          const next = [...metricConfig.fields];
                          next[idx].key = e.target.value;
                          setMetricConfig({ ...metricConfig, fields: next });
                        }}
                        placeholder="键名 key (如 sharpe)"
                        className="flex-1 bg-[#111827] border border-slate-700 rounded px-2 py-1 text-slate-100"
                      />
                      <input
                        type="text"
                        value={field.label}
                        onChange={(e) => {
                          const next = [...metricConfig.fields];
                          next[idx].label = e.target.value;
                          setMetricConfig({ ...metricConfig, fields: next });
                        }}
                        placeholder="标签 label (如 Sharpe)"
                        className="flex-1 bg-[#111827] border border-slate-700 rounded px-2 py-1 text-slate-100"
                      />
                      <select
                        value={field.format || ''}
                        onChange={(e) => {
                          const next = [...metricConfig.fields];
                          next[idx].format = e.target.value || undefined;
                          setMetricConfig({ ...metricConfig, fields: next });
                        }}
                        className="bg-[#111827] border border-slate-700 rounded px-2 py-1 text-slate-100"
                      >
                        <option value="">数值 (Number)</option>
                        <option value="percent">百分比 (Percent %)</option>
                        <option value="currency">金额 (Currency)</option>
                      </select>
                      <button
                        type="button"
                        onClick={() => {
                          const next = metricConfig.fields.filter((_, i) => i !== idx);
                          setMetricConfig({ ...metricConfig, fields: next });
                        }}
                        className="p-1 text-slate-500 hover:text-rose-400"
                      >
                        <Trash2 className="w-4 h-4" />
                      </button>
                    </div>
                  ))}
                </div>
              </div>

              <div className="pt-2 flex justify-end">
                <button
                  onClick={handleSaveWorkspaceConfig}
                  className="px-4 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded font-medium transition-colors"
                >
                  保存工作区设置
                </button>
              </div>
            </div>
          )}

          {/* Tab 2: 全局偏好配置 */}
          {activeTab === 'global' && (
            <div className="space-y-4">
              <div className="space-y-1.5">
                <label className="text-slate-300 font-semibold">外部编辑器命令 (Editor Command)</label>
                <input
                  type="text"
                  value={globalConfig.editor_command}
                  onChange={(e) =>
                    setGlobalConfig({ ...globalConfig, editor_command: e.target.value })
                  }
                  placeholder="code 或 pycharm"
                  className="w-full bg-[#0b0f19] border border-slate-700 rounded px-3 py-1.5 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
                />
                <p className="text-[11px] text-slate-500">
                  点击 [ IDE ] 时调用的系统可执行指令。
                </p>
              </div>

              <div className="space-y-1.5">
                <label className="text-slate-300 font-semibold">Axum REST 服务端口 (Server Port)</label>
                <input
                  type="number"
                  value={globalConfig.server_port}
                  onChange={(e) =>
                    setGlobalConfig({
                      ...globalConfig,
                      server_port: Number(e.target.value) || 28888,
                    })
                  }
                  className="w-full bg-[#0b0f19] border border-slate-700 rounded px-3 py-1.5 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
                />
              </div>

              <div className="pt-4 flex justify-end">
                <button
                  onClick={handleSaveGlobalConfig}
                  className="px-4 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded font-medium transition-colors"
                >
                  保存全局偏好
                </button>
              </div>
            </div>
          )}

          {/* Tab 3: 灾备归档管理 */}
          {activeTab === 'backups' && (
            <div className="space-y-4">
              {/* 立即备份 */}
              <div className="p-3 bg-[#0b0f19] border border-[#1e293b] rounded-lg space-y-2">
                <span className="font-semibold text-slate-200">创建全库 ZIP 灾备快照</span>
                <div className="flex space-x-2">
                  <input
                    type="text"
                    value={backupNote}
                    onChange={(e) => setBackupNote(e.target.value)}
                    placeholder="备注（可选）"
                    className="flex-1 bg-[#111827] border border-slate-700 rounded px-3 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
                  />
                  <button
                    onClick={handleCreateBackup}
                    className="flex items-center space-x-1.5 px-4 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded font-medium transition-colors"
                  >
                    <Archive className="w-3.5 h-3.5" />
                    <span>立即备份</span>
                  </button>
                </div>
              </div>

              {/* 历史备份列表 */}
              <div className="space-y-2">
                <span className="font-semibold text-slate-400 uppercase tracking-wider text-[11px]">
                  历史灾备包 ({backups.length})
                </span>
                <div className="space-y-1.5 max-h-56 overflow-y-auto font-mono text-xs">
                  {backups.map((b) => (
                    <div
                      key={b.filename}
                      className="p-3 bg-[#0b0f19] border border-[#1e293b] rounded-lg flex items-center justify-between"
                    >
                      <div className="space-y-1">
                        <div className="font-bold text-slate-200">{b.filename}</div>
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
                        onClick={() => handleRestoreBackup(b.filename)}
                        className="flex items-center space-x-1 px-3 py-1.5 bg-slate-800 hover:bg-slate-700 text-slate-200 rounded font-sans font-medium transition-colors"
                      >
                        <RotateCcw className="w-3.5 h-3.5 text-emerald-400" />
                        <span>一键还原</span>
                      </button>
                    </div>
                  ))}
                  {backups.length === 0 && (
                    <div className="p-4 text-center text-slate-500">暂无历史备份包</div>
                  )}
                </div>
              </div>
            </div>
          )}

          {/* Tab 4: 锁定管理 */}
          {activeTab === 'locks' && (
            <div className="space-y-4">
              <div className="p-4 bg-[#0b0f19] border border-[#1e293b] rounded-lg space-y-3">
                <div>
                  <h4 className="font-bold text-slate-100 mb-1">物理锁定机制 (.lock)</h4>
                  <p className="text-xs text-slate-400 leading-relaxed">
                    版本锁定由策略目录下的物理 <code className="text-emerald-400 font-mono">.lock</code> 文件控制。锁定后禁止修改与删除。
                  </p>
                </div>

                <div className="pt-2">
                  <button
                    onClick={handleClearAllLocks}
                    className="flex items-center space-x-2 px-4 py-2 bg-amber-950/60 hover:bg-amber-900/80 text-amber-300 border border-amber-800/80 rounded font-medium transition-colors"
                  >
                    <Unlock className="w-4 h-4 text-amber-400" />
                    <span>一键清除全库所有锁定标识 (.lock)</span>
                  </button>
                </div>
              </div>
            </div>
          )}
        </div>

        {/* 底部关闭 */}
        <div className="p-3 bg-[#182234] border-t border-[#1e293b] flex items-center justify-end text-xs">
          <button
            onClick={() => setSettingsModalOpen(false)}
            className="px-4 py-1.5 bg-slate-800 hover:bg-slate-700 text-slate-300 rounded font-medium transition-colors"
          >
            关闭
          </button>
        </div>
      </div>
    </div>
  );
};
