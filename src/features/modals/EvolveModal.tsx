import React, { useState, useEffect } from 'react';
import { X, Plus, GitMerge, AlertCircle, Copy, FilePlus, Check } from 'lucide-react';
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
  const [selectedParents, setSelectedParents] = useState<string[]>([]);
  const [seedParent, setSeedParent] = useState<string>('');
  const [branchMode, setBranchMode] = useState<'same' | 'new'>('same');
  const [newBranchName, setNewBranchName] = useState('');
  const [contentMode, setContentMode] = useState<'clone' | 'empty'>('clone');
  const [error, setError] = useState<string | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [parentSearch, setParentSearch] = useState('');

  const nextId = overview?.workspace?.next_version_id || 1;
  const versionsList = Object.keys(overview?.workspace?.versions || {});
  const activeBranch = overview?.workspace?.active_branch || 'main';

  // 过滤后的版本列表（支持搜索版本ID、分支、标题、描述）
  const filteredVersions = versionsList.filter((verId) => {
    if (!parentSearch.trim()) return true;
    const q = parentSearch.toLowerCase();
    const meta = overview?.workspace?.versions[verId];
    return (
      verId.toLowerCase().includes(q) ||
      meta?.branch?.toLowerCase().includes(q) ||
      meta?.title?.toLowerCase().includes(q) ||
      meta?.summary?.toLowerCase().includes(q)
    );
  });

  useEffect(() => {
    if (isEvolveModalOpen) {
      setError(null);
      setName('');
      setTitle('');
      setSummary('');
      setParentSearch('');

      // 默认优先勾选当前选中卡片，其次为当前活动版本
      const initialParent =
        selectedVersionId || overview?.workspace?.active_version || versionsList[0];
      if (initialParent && versionsList.includes(initialParent)) {
        setSelectedParents([initialParent]);
        setSeedParent(initialParent);

        // 检测选中父版本是否为其所在分支的最新 Head
        const parentBranch = overview?.workspace?.versions[initialParent]?.branch;
        const branchHead = parentBranch ? overview?.workspace?.branches[parentBranch] : null;
        if (branchHead && initialParent !== branchHead) {
          // 从历史旧版本派生 -> 自动开启新建分支模式
          setBranchMode('new');
        } else {
          setBranchMode('same');
        }
      } else {
        setSelectedParents([]);
        setSeedParent('');
        setBranchMode('same');
      }

      setNewBranchName('');
      setContentMode('clone');
    }
  }, [isEvolveModalOpen, selectedVersionId, overview]);

  if (!isEvolveModalOpen) return null;

  const toggleParent = (verId: string) => {
    setSelectedParents((prev) => {
      let next: string[];
      if (prev.includes(verId)) {
        next = prev.filter((p) => p !== verId);
      } else {
        next = [...prev, verId];
      }
      if (next.length > 0 && !next.includes(seedParent)) {
        setSeedParent(next[0]);
      }
      return next;
    });
  };

  const isMergeMode = selectedParents.length >= 2;
  const isRootMode = selectedParents.length === 0;
  const isSingleParent = selectedParents.length === 1;

  // 目标分支
  let defaultBranch = activeBranch;
  if (isSingleParent && overview?.workspace?.versions[selectedParents[0]]) {
    defaultBranch = overview.workspace.versions[selectedParents[0]].branch;
  }
  const targetBranch = branchMode === 'same' ? defaultBranch : newBranchName.trim();

  const fullVersionIdPreview = name.trim() ? name.trim() : `<策略名称>`;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);

    if (!name.trim()) {
      setError('请输入策略名称');
      return;
    }

    if (!/^[a-zA-Z0-9_-]+$/.test(name.trim())) {
      setError('策略名称仅支持英文字母、数字、下划线(_)与短横线(-)');
      return;
    }

    if (!title.trim()) {
      setError('请输入版本标题');
      return;
    }

    if (branchMode === 'new' && !newBranchName.trim()) {
      setError('请输入新分支名称');
      return;
    }

    setIsSubmitting(true);
    try {
      let newVer: any;
      if (isMergeMode) {
        // 多父合并模式
        newVer = await api.mergeVersions({
          name: name.trim(),
          branch: targetBranch,
          parents: selectedParents,
          seed_parent: seedParent || selectedParents[0] || null,
          title: title.trim(),
          summary: summary.trim(),
        });
      } else {
        // 初始或单父派生模式
        newVer = await api.createVersion({
          name: name.trim(),
          branch: targetBranch,
          parent: isRootMode || contentMode === 'empty' ? null : selectedParents[0],
          is_empty: isRootMode || contentMode === 'empty',
          title: title.trim(),
          summary: summary.trim(),
        });
      }

      setEvolveModalOpen(false);
      await loadOverview();
      if (newVer?.id) {
        await selectVersion(newVer.id);
      }
    } catch (err: any) {
      setError(api.extractErrorMessage(err));
    } finally {
      setIsSubmitting(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 select-none">
      <div className="w-full max-w-lg bg-[#111827] border border-slate-800 rounded-xl shadow-2xl overflow-hidden flex flex-col max-h-[90vh]">
        {/* 标题栏 */}
        <div className="h-13 bg-[#161f30] border-b border-[#1e293b] px-4 flex items-center justify-between flex-shrink-0">
          <div className="flex items-center space-x-2 text-slate-100 font-semibold text-sm">
            {isMergeMode ? (
              <GitMerge className="w-4 h-4 text-purple-400" />
            ) : (
              <Plus className="w-4 h-4 text-emerald-400" />
            )}
            <span>
              {isMergeMode
                ? '分支合并'
                : isRootMode
                  ? '新建初始版本'
                  : '新建版本'}
            </span>
          </div>
          <button
            onClick={() => setEvolveModalOpen(false)}
            className="p-1 text-slate-400 hover:text-slate-200 hover:bg-slate-800 rounded transition-colors"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* 表单内容 */}
        <form onSubmit={handleSubmit} className="p-5 space-y-4 text-xs overflow-y-auto flex-1">
          {error && (
            <div className="p-3 bg-rose-950/50 border border-rose-800 rounded-lg flex items-center space-x-2 text-rose-300">
              <AlertCircle className="w-4 h-4 flex-shrink-0" />
              <span>{error}</span>
            </div>
          )}

          {/* 目录预览与模式标识 */}
          <div className="bg-[#0b0f19] border border-slate-800 p-2.5 rounded-lg flex items-center justify-between font-mono">
            <div className="flex items-center space-x-2">
              <span className="text-slate-400">预估版本:</span>
              <span className="text-slate-200 font-bold">v{nextId}</span>
            </div>
            <div className="flex items-center space-x-2">
              <span
                className={`text-[10px] px-1.5 py-0.5 rounded font-sans font-medium border ${isMergeMode
                    ? 'bg-purple-950/60 text-purple-300 border-purple-800/80'
                    : isRootMode
                      ? 'bg-amber-950/60 text-amber-300 border-amber-800/80'
                      : 'bg-emerald-950/60 text-emerald-300 border-emerald-800/80'
                  }`}
              >
                {isMergeMode
                  ? `分支合并 (${selectedParents.length})`
                  : isRootMode
                    ? '初始版本'
                    : '派生版本'}
              </span>
              <span className="text-emerald-400 font-bold">{fullVersionIdPreview}</span>
            </div>
          </div>

          {/* 策略名称 */}
          <div className="space-y-1">
            <label className="text-slate-300 font-medium">策略名称</label>
            <input
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="策略名称"
              className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-2.5 py-1.5 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
              autoFocus
            />
          </div>

          {/* 父版本多选与搜索列表 */}
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <div className="flex items-center space-x-2">
                <label className="text-slate-300 font-medium">父版本</label>
                <span className="text-[10px] text-slate-500 font-mono">
                  已选 {selectedParents.length} 个
                </span>
              </div>
              {selectedParents.length > 0 && (
                <button
                  type="button"
                  onClick={() => setSelectedParents([])}
                  className="text-[10px] text-slate-400 hover:text-rose-400 transition-colors"
                >
                  清空
                </button>
              )}
            </div>

            {/* 已选父版本 Chips 区域 */}
            <div className="p-2 bg-[#0b0f19] border border-slate-800 rounded-lg min-h-[38px] flex flex-wrap items-center gap-1.5 font-mono">
              {selectedParents.length === 0 ? (
                <span className="text-slate-500 text-[11px] font-sans">
                  初始版本（不继承前序代码）
                </span>
              ) : (
                selectedParents.map((p) => {
                  const pMeta = overview?.workspace?.versions[p];
                  return (
                    <span
                      key={p}
                      className="inline-flex items-center space-x-1 px-2 py-0.5 rounded bg-emerald-950/80 border border-emerald-700/80 text-emerald-200 text-[11px]"
                    >
                      <span className="font-semibold">{p}</span>
                      {pMeta?.branch && (
                        <span className="text-[10px] text-emerald-400/70">({pMeta.branch})</span>
                      )}
                      <button
                        type="button"
                        onClick={() => toggleParent(p)}
                        className="text-emerald-400 hover:text-rose-300 hover:bg-emerald-900/50 rounded-full p-0.5 transition-colors"
                        title="移除此父版本"
                      >
                        <X className="w-2.5 h-2.5" />
                      </button>
                    </span>
                  );
                })
              )}
            </div>

            {/* 父版本搜索过滤与选择列表 */}
            {versionsList.length > 0 && (
              <div className="bg-[#0b0f19] border border-slate-800 rounded-lg overflow-hidden flex flex-col">
                <div className="px-2.5 py-1.5 border-b border-slate-800 bg-[#111827]/60 flex items-center justify-between">
                  <input
                    type="text"
                    value={parentSearch}
                    onChange={(e) => setParentSearch(e.target.value)}
                    placeholder="搜索版本或分支..."
                    className="w-full bg-transparent text-xs text-slate-200 placeholder-slate-500 focus:outline-none font-mono"
                  />
                  {parentSearch && (
                    <button
                      type="button"
                      onClick={() => setParentSearch('')}
                      className="text-slate-500 hover:text-slate-300 ml-1"
                    >
                      <X className="w-3 h-3" />
                    </button>
                  )}
                </div>

                <div className="max-h-40 overflow-y-auto divide-y divide-slate-800/60 font-mono text-xs">
                  {filteredVersions.length === 0 ? (
                    <div className="p-3 text-center text-slate-500 font-sans text-[11px]">
                      未匹配到包含 "{parentSearch}" 的版本
                    </div>
                  ) : (
                    filteredVersions.map((verId) => {
                      const isChecked = selectedParents.includes(verId);
                      const verMeta = overview?.workspace?.versions[verId];
                      return (
                        <button
                          key={verId}
                          type="button"
                          onClick={() => toggleParent(verId)}
                          className={`w-full p-2 text-left flex items-center justify-between transition-colors ${isChecked
                              ? 'bg-emerald-950/40 text-emerald-100 hover:bg-emerald-950/60'
                              : 'text-slate-300 hover:bg-slate-800/60 hover:text-slate-100'
                            }`}
                        >
                          <div className="flex items-center space-x-2 truncate pr-2">
                            <div
                              className={`w-3.5 h-3.5 rounded flex items-center justify-center flex-shrink-0 transition-colors ${isChecked
                                  ? 'bg-emerald-600 text-white'
                                  : 'border border-slate-600 bg-[#161f30]'
                                }`}
                            >
                              {isChecked && <Check className="w-2.5 h-2.5" />}
                            </div>
                            <span className="font-semibold text-slate-100">{verId}</span>
                            {verMeta?.branch && (
                              <span className="text-[10px] px-1 py-0.2 rounded bg-slate-800 text-slate-400 border border-slate-700/60">
                                {verMeta.branch}
                              </span>
                            )}
                            {verMeta?.title && (
                              <span className="text-slate-400 font-sans truncate text-[11px]">
                                {verMeta.title}
                              </span>
                            )}
                          </div>
                          {selectedVersionId === verId && (
                            <span className="text-[10px] text-emerald-400 font-sans px-1 rounded bg-emerald-950/60 border border-emerald-800/40 flex-shrink-0">
                              当前卡片
                            </span>
                          )}
                        </button>
                      );
                    })
                  )}
                </div>
              </div>
            )}
          </div>

          {/* 多父模式下的基础代码来源 */}
          {isMergeMode && (
            <div className="p-2.5 bg-[#0b0f19] border border-purple-900/60 rounded-lg space-y-1.5 font-mono">
              <label className="text-purple-300 font-medium text-[11px] block">
                代码基础来源:
              </label>
              <div className="flex flex-wrap gap-1.5">
                {selectedParents.map((p) => (
                  <button
                    key={p}
                    type="button"
                    onClick={() => setSeedParent(p)}
                    className={`px-2 py-1 rounded text-xs transition-all ${seedParent === p
                        ? 'bg-purple-600 text-white font-medium'
                        : 'bg-[#111827] text-slate-400 hover:text-slate-200 border border-slate-800'
                      }`}
                  >
                    {p}
                  </button>
                ))}
              </div>
            </div>
          )}

          {/* 单父模式下的代码继承/基础模板切换 */}
          {isSingleParent && (
            <div className="grid grid-cols-2 gap-1.5 bg-[#0b0f19] p-1 rounded-lg border border-slate-800">
              <button
                type="button"
                onClick={() => setContentMode('clone')}
                className={`py-1 rounded text-center flex items-center justify-center space-x-1 transition-all ${contentMode === 'clone'
                    ? 'bg-slate-800 text-emerald-300 font-medium shadow-sm border border-slate-700/60'
                    : 'text-slate-400 hover:text-slate-200'
                  }`}
              >
                <Copy className="w-3 h-3" />
                <span>继承代码</span>
              </button>
              <button
                type="button"
                onClick={() => setContentMode('empty')}
                className={`py-1 rounded text-center flex items-center justify-center space-x-1 transition-all ${contentMode === 'empty'
                    ? 'bg-slate-800 text-emerald-300 font-medium shadow-sm border border-slate-700/60'
                    : 'text-slate-400 hover:text-slate-200'
                  }`}
              >
                <FilePlus className="w-3 h-3" />
                <span>基础模板</span>
              </button>
            </div>
          )}

          {/* 分支设置 */}
          <div className="space-y-1.5">
            <label className="text-slate-300 font-medium">目标分支</label>
            <div className="grid grid-cols-2 gap-1 bg-[#0b0f19] p-1 rounded-lg border border-slate-800">
              <button
                type="button"
                onClick={() => setBranchMode('same')}
                className={`py-1 rounded text-center transition-all ${branchMode === 'same'
                    ? 'bg-slate-800 text-emerald-300 font-medium shadow-sm border border-slate-700/60'
                    : 'text-slate-400 hover:text-slate-200'
                  }`}
              >
                同分支 ({defaultBranch})
              </button>
              <button
                type="button"
                onClick={() => setBranchMode('new')}
                className={`py-1 rounded text-center transition-all ${branchMode === 'new'
                    ? 'bg-slate-800 text-emerald-300 font-medium shadow-sm border border-slate-700/60'
                    : 'text-slate-400 hover:text-slate-200'
                  }`}
              >
                新建分支
              </button>
            </div>
            {branchMode === 'new' && (
              <input
                type="text"
                value={newBranchName}
                onChange={(e) => setNewBranchName(e.target.value)}
                placeholder="新分支名称"
                className="w-full mt-1 bg-[#0b0f19] border border-slate-700 rounded px-2.5 py-1 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
              />
            )}
          </div>

          {/* 策略标题与说明 */}
          <div className="space-y-1">
            <label className="text-slate-300 font-medium">策略标题</label>
            <input
              type="text"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="策略标题"
              className="w-full bg-[#0b0f19] border border-slate-700/80 rounded px-2.5 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
            />
          </div>

          <div className="space-y-1">
            <label className="text-slate-300 font-medium">策略描述</label>
            <textarea
              value={summary}
              onChange={(e) => setSummary(e.target.value)}
              rows={2}
              placeholder="策略描述..."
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
