import React, { useState, useEffect } from 'react';
import { X, GitMerge, AlertCircle, Check } from 'lucide-react';
import { useWorkspaceStore } from '../../store/workspaceStore';
import * as api from '../../api/client';

export const MergeModal: React.FC = () => {
  const {
    isMergeModalOpen,
    setMergeModalOpen,
    overview,
    selectedVersionId,
    loadOverview,
    selectVersion,
  } = useWorkspaceStore();

  const [name, setName] = useState('');
  const [title, setTitle] = useState('');
  const [summary, setSummary] = useState('');
  const [selectedParents, setSelectedParents] = useState<string[]>([]);
  const [seedParent, setSeedParent] = useState<string>('');
  const [targetBranch, setTargetBranch] = useState('main');
  const [isCustomBranch, setIsCustomBranch] = useState(false);
  const [customBranchName, setCustomBranchName] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);

  const nextId = overview?.workspace?.next_version_id || 1;
  const versionsList = Object.keys(overview?.workspace?.versions || {});
  const branchesList = Object.keys(overview?.workspace?.branches || {});

  useEffect(() => {
    if (isMergeModalOpen) {
      setError(null);
      setName('');
      setTitle('');
      setSummary('');

      // 默认勾选当前选中节点及其相关节点
      if (selectedVersionId) {
        const otherVers = versionsList.filter((v) => v !== selectedVersionId);
        const second = otherVers.length > 0 ? [otherVers[0]] : [];
        setSelectedParents([selectedVersionId, ...second]);
        setSeedParent(selectedVersionId);
      } else if (versionsList.length >= 2) {
        setSelectedParents([versionsList[0], versionsList[1]]);
        setSeedParent(versionsList[0]);
      } else {
        setSelectedParents(versionsList);
        setSeedParent(versionsList[0] || '');
      }

      setTargetBranch('main');
      setIsCustomBranch(false);
      setCustomBranchName('');
    }
  }, [isMergeModalOpen, selectedVersionId, overview]);

  if (!isMergeModalOpen) return null;

  const toggleParent = (verId: string) => {
    if (selectedParents.includes(verId)) {
      const next = selectedParents.filter((v) => v !== verId);
      setSelectedParents(next);
      if (seedParent === verId) {
        setSeedParent(next[0] || '');
      }
    } else {
      const next = [...selectedParents, verId];
      setSelectedParents(next);
      if (!seedParent) setSeedParent(verId);
    }
  };

  const fullVersionIdPreview = name.trim() ? `v${nextId}_${name.trim()}` : `v${nextId}_<name>`;
  const finalBranch = isCustomBranch ? customBranchName.trim() : targetBranch;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);

    if (!name.trim()) {
      setError('请输入合并版本别名');
      return;
    }

    if (!/^[a-zA-Z0-9_-]+$/.test(name.trim())) {
      setError('版本别名仅支持英文、数字、下划线(_)与短横线(-)');
      return;
    }

    if (selectedParents.length < 2) {
      setError('多父合并必须至少选择 2 个父版本');
      return;
    }

    if (!finalBranch) {
      setError('请选择或输入目标分支');
      return;
    }

    if (!title.trim()) {
      setError('请输入策略标题');
      return;
    }

    setIsSubmitting(true);
    try {
      const newVer = await api.mergeVersions({
        name: name.trim(),
        branch: finalBranch,
        parents: selectedParents,
        seed_parent: seedParent || null,
        title: title.trim(),
        summary: summary.trim(),
      });

      setMergeModalOpen(false);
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
            <GitMerge className="w-4 h-4 text-purple-400" />
            <span>分支合并</span>
          </div>
          <button
            onClick={() => setMergeModalOpen(false)}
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
            <span className="text-purple-400 font-bold">{fullVersionIdPreview}</span>
          </div>

          {/* 版本别名 */}
          <div className="space-y-1">
            <label className="text-slate-300 font-medium">合并版本别名</label>
            <input
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="如 combo_merge 或 rsi_atr"
              className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-2.5 py-1.5 text-xs text-slate-100 font-mono focus:outline-none focus:border-purple-500"
              autoFocus
            />
          </div>

          {/* 勾选多父节点 */}
          <div className="space-y-1.5">
            <label className="text-slate-300 font-medium">选择合并父版本 (至少勾选 2 个)</label>
            <div className="bg-[#0b0f19] border border-slate-800 rounded-lg p-2 max-h-36 overflow-y-auto space-y-1 font-mono">
              {versionsList.map((v) => {
                const isChecked = selectedParents.includes(v);
                return (
                  <div
                    key={v}
                    onClick={() => toggleParent(v)}
                    className={`flex items-center justify-between px-2.5 py-1.5 rounded-md cursor-pointer transition-colors ${
                      isChecked
                        ? 'bg-purple-950/40 text-purple-200 border border-purple-800/60'
                        : 'hover:bg-slate-800/60 text-slate-400 border border-transparent'
                    }`}
                  >
                    <div className="flex items-center space-x-2">
                      <div
                        className={`w-3.5 h-3.5 rounded flex items-center justify-center border ${
                          isChecked ? 'bg-purple-600 border-purple-500 text-white' : 'border-slate-600'
                        }`}
                      >
                        {isChecked && <Check className="w-2.5 h-2.5" />}
                      </div>
                      <span className="font-semibold text-slate-200">{v}</span>
                    </div>
                    <span className="text-[10px] text-slate-500">
                      {overview?.workspace?.versions[v]?.branch}
                    </span>
                  </div>
                );
              })}
            </div>
          </div>

          {/* 选择底子模板与目标分支 */}
          <div className="grid grid-cols-2 gap-3">
            <div className="space-y-1">
              <label className="text-slate-300 font-medium">基础模板 (Seed)</label>
              <select
                value={seedParent}
                onChange={(e) => setSeedParent(e.target.value)}
                className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-2.5 py-1.5 text-xs text-slate-100 font-mono focus:outline-none focus:border-purple-500"
              >
                {selectedParents.map((p) => (
                  <option key={p} value={p}>
                    继承自 {p}
                  </option>
                ))}
                <option value="">空白模板（手动重构）</option>
              </select>
            </div>

            <div className="space-y-1">
              <label className="text-slate-300 font-medium">目标分支</label>
              <div className="flex space-x-1">
                {!isCustomBranch ? (
                  <select
                    value={targetBranch}
                    onChange={(e) => {
                      if (e.target.value === '__new__') {
                        setIsCustomBranch(true);
                      } else {
                        setTargetBranch(e.target.value);
                      }
                    }}
                    className="flex-1 bg-[#0b0f19] border border-slate-700/80 rounded px-2.5 py-1.5 text-xs text-slate-100 font-mono focus:outline-none focus:border-purple-500"
                  >
                    {branchesList.map((b) => (
                      <option key={b} value={b}>
                        {b}
                      </option>
                    ))}
                    <option value="__new__">+ 开辟新分支...</option>
                  </select>
                ) : (
                  <div className="flex-1 flex space-x-1">
                    <input
                      type="text"
                      value={customBranchName}
                      onChange={(e) => setCustomBranchName(e.target.value)}
                      placeholder="分支名，如 main"
                      className="flex-1 bg-[#0b0f19] border border-slate-700 rounded px-2 py-1 text-xs text-slate-100 font-mono focus:outline-none focus:border-purple-500"
                      autoFocus
                    />
                    <button
                      type="button"
                      onClick={() => setIsCustomBranch(false)}
                      className="px-2 bg-slate-800 text-slate-400 rounded hover:text-slate-200"
                    >
                      ✕
                    </button>
                  </div>
                )}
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
              placeholder="如 多分支合并：双均线 + RSI 震荡过滤"
              className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-2.5 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-purple-500"
            />
          </div>

          <div className="space-y-1">
            <label className="text-slate-300 font-medium">合并描述</label>
            <textarea
              value={summary}
              onChange={(e) => setSummary(e.target.value)}
              rows={3}
              placeholder="说明特性融合要点与参数组合..."
              className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-2.5 py-1.5 text-xs text-slate-200 focus:outline-none focus:border-purple-500 resize-none leading-relaxed font-sans"
            />
          </div>

          {/* 底部按钮 */}
          <div className="pt-3 border-t border-[#1e293b] flex items-center justify-end space-x-2">
            <button
              type="button"
              onClick={() => setMergeModalOpen(false)}
              className="px-4 py-1.5 bg-slate-800 hover:bg-slate-700 text-slate-300 rounded font-medium transition-colors"
            >
              取消
            </button>
            <button
              type="submit"
              disabled={isSubmitting}
              className="px-4 py-1.5 bg-purple-600 hover:bg-purple-500 text-white rounded font-medium transition-colors shadow-sm active:scale-[0.98]"
            >
              {isSubmitting ? '正在合并...' : '创建合并版本'}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};

