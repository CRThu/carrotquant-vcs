import React, { useState, useEffect } from 'react';
import { X, GitFork, AlertCircle, Copy, FilePlus } from 'lucide-react';
import { useWorkspaceStore } from '../../store/workspaceStore';
import * as api from '../../api/client';

export const EvolveModal: React.FC = () => {
  const {
    isEvolveModalOpen,
    setEvolveModalOpen,
    overview,
    selectedVersionId,
    loadOverview,
    selectVersion,
  } = useWorkspaceStore();

  const [name, setName] = useState('');
  const [title, setTitle] = useState('');
  const [summary, setSummary] = useState('');
  const [parentVersion, setParentVersion] = useState('');
  const [branchMode, setBranchMode] = useState<'same' | 'new'>('same');
  const [newBranchName, setNewBranchName] = useState('');
  const [contentMode, setContentMode] = useState<'clone' | 'empty'>('clone');
  const [error, setError] = useState<string | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);

  const nextId = overview?.workspace?.next_version_id || 1;
  const versionsList = Object.keys(overview?.workspace?.versions || {});
  const activeBranch = overview?.workspace?.active_branch || 'main';

  useEffect(() => {
    if (isEvolveModalOpen) {
      setError(null);
      setName('');
      setTitle('');
      setSummary('');
      setParentVersion(selectedVersionId || overview?.workspace?.active_version || (versionsList[0] || ''));
      setBranchMode('same');
      setNewBranchName('');
      setContentMode('clone');
    }
  }, [isEvolveModalOpen, selectedVersionId, overview]);

  if (!isEvolveModalOpen) return null;

  const targetBranch = branchMode === 'same'
    ? (overview?.workspace?.versions[parentVersion]?.branch || activeBranch)
    : newBranchName.trim();

  const fullVersionIdPreview = name.trim() ? `v${nextId}_${name.trim()}` : `v${nextId}_<name>`;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);

    if (!name.trim()) {
      setError('请输入版本别名');
      return;
    }

    if (!/^[a-zA-Z0-9_-]+$/.test(name.trim())) {
      setError('版本别名仅支持英文字母、数字、下划线(_)与短横线(-)');
      return;
    }

    if (!title.trim()) {
      setError('请输入策略标题');
      return;
    }

    if (branchMode === 'new' && !newBranchName.trim()) {
      setError('请输入新分支名称');
      return;
    }

    setIsSubmitting(true);
    try {
      const newVer = await api.createVersion({
        name: name.trim(),
        branch: targetBranch,
        parent: contentMode === 'empty' ? null : parentVersion || null,
        is_empty: contentMode === 'empty',
        title: title.trim(),
        summary: summary.trim(),
      });

      setEvolveModalOpen(false);
      await loadOverview();
      await selectVersion(newVer.id);
    } catch (err: any) {
      setError(api.extractErrorMessage(err));
    } finally {
      setIsSubmitting(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 select-none">
      <div className="w-full max-w-lg bg-[#111827] border border-slate-800 rounded-xl shadow-2xl overflow-hidden flex flex-col">
        {/* 标题栏 */}
        <div className="h-13 bg-[#161f30] border-b border-[#1e293b] px-4 flex items-center justify-between">
          <div className="flex items-center space-x-2 text-slate-100 font-semibold text-sm">
            <GitFork className="w-4 h-4 text-emerald-400" />
            <span>新建策略版本</span>
          </div>
          <button
            onClick={() => setEvolveModalOpen(false)}
            className="p-1 text-slate-400 hover:text-slate-200 hover:bg-slate-800 rounded transition-colors"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* 表单内容 */}
        <form onSubmit={handleSubmit} className="p-5 space-y-4 text-xs">
          {error && (
            <div className="p-3 bg-rose-950/50 border border-rose-800 rounded-lg flex items-center space-x-2 text-rose-300">
              <AlertCircle className="w-4 h-4 flex-shrink-0" />
              <span>{error}</span>
            </div>
          )}

          {/* 自增 ID 预览 */}
          <div className="bg-[#0b0f19] border border-slate-800 p-2.5 rounded-lg flex items-center justify-between font-mono">
            <span className="text-slate-400">生成的物理目录:</span>
            <span className="text-emerald-400 font-bold">{fullVersionIdPreview}</span>
          </div>

          {/* 版本别名与父版本 */}
          <div className="grid grid-cols-2 gap-3">
            <div className="space-y-1">
              <label className="text-slate-300 font-medium">版本别名</label>
              <input
                type="text"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="如 rsi_filter"
                className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-2.5 py-1.5 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
                autoFocus
              />
            </div>

            <div className="space-y-1">
              <label className="text-slate-300 font-medium">父版本 (Parent)</label>
              <select
                value={parentVersion}
                onChange={(e) => setParentVersion(e.target.value)}
                disabled={versionsList.length === 0}
                className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-2.5 py-1.5 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
              >
                {versionsList.length === 0 ? (
                  <option value="">(无父版本，作为根节点)</option>
                ) : (
                  versionsList.map((v) => (
                    <option key={v} value={v}>
                      {v}
                    </option>
                  ))
                )}
              </select>
            </div>
          </div>

          {/* 分支与初始代码模式 */}
          <div className="grid grid-cols-2 gap-3">
            {/* 分支模式 */}
            <div className="space-y-1.5">
              <label className="text-slate-300 font-medium">分支归属</label>
              <div className="grid grid-cols-2 gap-1 bg-[#0b0f19] p-1 rounded-lg border border-slate-800">
                <button
                  type="button"
                  onClick={() => setBranchMode('same')}
                  className={`py-1 rounded text-center transition-all ${
                    branchMode === 'same'
                      ? 'bg-slate-800 text-emerald-300 font-medium shadow-sm border border-slate-700/60'
                      : 'text-slate-400 hover:text-slate-200'
                  }`}
                >
                  当前分支
                </button>
                <button
                  type="button"
                  onClick={() => setBranchMode('new')}
                  className={`py-1 rounded text-center transition-all ${
                    branchMode === 'new'
                      ? 'bg-slate-800 text-emerald-300 font-medium shadow-sm border border-slate-700/60'
                      : 'text-slate-400 hover:text-slate-200'
                  }`}
                >
                  新分支
                </button>
              </div>
              {branchMode === 'new' && (
                <input
                  type="text"
                  value={newBranchName}
                  onChange={(e) => setNewBranchName(e.target.value)}
                  placeholder="分支名，如 feature-rsi"
                  className="w-full mt-1 bg-[#0b0f19] border border-slate-700 rounded px-2.5 py-1 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
                />
              )}
            </div>

            {/* 初始代码 */}
            <div className="space-y-1.5">
              <label className="text-slate-300 font-medium">初始代码</label>
              <div className="grid grid-cols-2 gap-1 bg-[#0b0f19] p-1 rounded-lg border border-slate-800">
                <button
                  type="button"
                  onClick={() => setContentMode('clone')}
                  className={`py-1 rounded text-center flex items-center justify-center space-x-1 transition-all ${
                    contentMode === 'clone'
                      ? 'bg-slate-800 text-emerald-300 font-medium shadow-sm border border-slate-700/60'
                      : 'text-slate-400 hover:text-slate-200'
                  }`}
                >
                  <Copy className="w-3 h-3" />
                  <span>克隆父版本</span>
                </button>
                <button
                  type="button"
                  onClick={() => setContentMode('empty')}
                  className={`py-1 rounded text-center flex items-center justify-center space-x-1 transition-all ${
                    contentMode === 'empty'
                      ? 'bg-slate-800 text-emerald-300 font-medium shadow-sm border border-slate-700/60'
                      : 'text-slate-400 hover:text-slate-200'
                  }`}
                >
                  <FilePlus className="w-3 h-3" />
                  <span>空白策略</span>
                </button>
              </div>
            </div>
          </div>

          {/* 策略标题与说明 */}
          <div className="space-y-1">
            <label className="text-slate-300 font-medium">策略标题</label>
            <input
              type="text"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="如 引入 RSI 震荡过滤增强"
              className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-2.5 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
            />
          </div>

          <div className="space-y-1">
            <label className="text-slate-300 font-medium">策略描述</label>
            <textarea
              value={summary}
              onChange={(e) => setSummary(e.target.value)}
              rows={3}
              placeholder="说明参数调整、因子设计或逻辑变更..."
              className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-2.5 py-1.5 text-xs text-slate-200 focus:outline-none focus:border-emerald-500 resize-none leading-relaxed font-sans"
            />
          </div>

          {/* 底部按钮 */}
          <div className="pt-3 border-t border-[#1e293b] flex items-center justify-end space-x-2">
            <button
              type="button"
              onClick={() => setEvolveModalOpen(false)}
              className="px-4 py-1.5 bg-slate-800 hover:bg-slate-700 text-slate-300 rounded font-medium transition-colors"
            >
              取消
            </button>
            <button
              type="submit"
              disabled={isSubmitting}
              className="px-4 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded font-medium transition-colors shadow-sm active:scale-[0.98]"
            >
              {isSubmitting ? '正在创建...' : '创建版本'}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};

