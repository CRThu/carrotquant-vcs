import React, { useState, useEffect } from 'react';
import { X, Plus, GitMerge, AlertCircle, Copy, FilePlus, Check, RefreshCw } from 'lucide-react';
import { useWorkspaceStore } from '../../store/workspaceStore';
import * as api from '../../api/client';
import { validateVersionName } from '../../utils/validation';
import { matchesVersionSearch } from '../../utils/versionUtils';
import { ModalShell } from './ModalShell';
import { useEscapeCapture } from '../../hooks/useEscapeCapture';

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
  const [isRollingName, setIsRollingName] = useState(false);
  const [parentSearch, setParentSearch] = useState('');
  const nameTouchedRef = React.useRef(false);

  useEscapeCapture(isEvolveModalOpen && isSubmitting, () => {});

  const nextId = overview?.workspace?.next_version_id || 1;
  const versionsList = Object.keys(overview?.workspace?.versions || {});
  const activeBranch = overview?.workspace?.active_branch || 'main';

  const filteredVersions = versionsList.filter((verId) =>
    matchesVersionSearch(verId, overview?.workspace?.versions[verId], parentSearch)
  );

  useEffect(() => {
    if (isEvolveModalOpen) {
      setIsSubmitting(false);
      setError(null);
      setName('');
      nameTouchedRef.current = false;
      setTitle('');
      setSummary('');
      setParentSearch('');

      let cancelled = false;
      api
        .getRandomVersionName?.()
        ?.then((suggested) => {
          if (!cancelled && !nameTouchedRef.current && suggested) {
            setName(suggested);
          }
        })
        .catch(() => {
          // 留空时后端创建接口仍会自动生成随机唯一名称
        });

      const initialParent =
        selectedVersionId || overview?.workspace?.active_version || versionsList[0];
      if (initialParent && versionsList.includes(initialParent)) {
        setSelectedParents([initialParent]);
        setSeedParent(initialParent);

        const parentBranch = overview?.workspace?.versions[initialParent]?.branch;
        const branchHead = parentBranch ? overview?.workspace?.branches[parentBranch] : null;
        if (branchHead && initialParent !== branchHead) {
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
      return () => {
        cancelled = true;
      };
    }
    // 仅在弹窗打开瞬间初始化表单，避免后台 overview 刷新冲掉用户输入
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isEvolveModalOpen]);

  if (!isEvolveModalOpen) return null;

  const toggleParent = (verId: string) => {
    setSelectedParents((prev) => {
      const next = prev.includes(verId)
        ? prev.filter((p) => p !== verId)
        : [...prev, verId];
      if (next.length > 0 && !next.includes(seedParent)) {
        setSeedParent(next[0]);
      }
      return next;
    });
  };

  const isMergeMode = selectedParents.length >= 2;
  const isRootMode = selectedParents.length === 0;
  const isInitialWorkspace = versionsList.length === 0;
  const isSingleParent = selectedParents.length === 1;

  let defaultBranch = activeBranch;
  if (isSingleParent && overview?.workspace?.versions[selectedParents[0]]) {
    defaultBranch = overview.workspace.versions[selectedParents[0]].branch;
  }
  const targetBranch = branchMode === 'same' ? defaultBranch : newBranchName.trim();

  const fullVersionIdPreview = name.trim() ? name.trim() : '<目录名>';

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (isSubmitting) return;
    setError(null);

    if (name.trim()) {
      const nameErr = validateVersionName(name, '目录名');
      if (nameErr) {
        setError(nameErr);
        return;
      }
    }

    if (!title.trim()) {
      setError('请输入版本标题');
      return;
    }

    if (branchMode === 'new' && !newBranchName.trim()) {
      setError('请输入新分支名称');
      return;
    }

    const epoch = useWorkspaceStore.getState().sessionEpoch;
    setIsSubmitting(true);
    try {
      let newVer: any;
      if (isMergeMode) {
        newVer = await api.mergeVersions({
          dir: name.trim(),
          branch: targetBranch,
          parents: selectedParents,
          base_parent: seedParent || selectedParents[0] || null,
          title: title.trim(),
          summary: summary.trim(),
        });
      } else {
        newVer = await api.createVersion({
          dir: name.trim(),
          branch: targetBranch,
          parent: isRootMode ? null : selectedParents[0],
          is_empty: isRootMode || contentMode === 'empty',
          title: title.trim(),
          summary: summary.trim(),
        });
      }

      if (epoch !== useWorkspaceStore.getState().sessionEpoch) return;
      setEvolveModalOpen(false);
      await loadOverview();
      if (epoch !== useWorkspaceStore.getState().sessionEpoch) return;
      if (newVer?.id) {
        await selectVersion(newVer.id);
      }
    } catch (err: any) {
      if (epoch === useWorkspaceStore.getState().sessionEpoch) {
        setError(api.extractErrorMessage(err));
      }
    } finally {
      if (epoch === useWorkspaceStore.getState().sessionEpoch) {
        setIsSubmitting(false);
      }
    }
  };

  return (
    <ModalShell
      title={
        isMergeMode
          ? '分支合并'
          : isRootMode
            ? isInitialWorkspace
              ? '新建初始版本'
              : '新建根节点'
            : '新建版本'
      }
      icon={
        isMergeMode ? (
          <GitMerge className="w-4 h-4 text-accent" />
        ) : (
          <Plus className="w-4 h-4 text-accent" />
        )
      }
      maxWidthClass="max-w-lg"
      heightClass="max-h-[90vh]"
      onClose={() => {
        if (!isSubmitting) setEvolveModalOpen(false);
      }}
      footer={
        <div className="flex items-center justify-end space-x-2 text-xs">
          <button
            type="button"
            disabled={isSubmitting}
            onClick={() => setEvolveModalOpen(false)}
            className="px-4 py-1.5 bg-surface hover:bg-hover disabled:opacity-50 text-ink-secondary border border-line rounded font-medium transition-colors"
          >
            取消
          </button>
          <button
            type="submit"
            form="evolve-version-form"
            disabled={isSubmitting}
            className="px-4 py-1.5 bg-accent hover:bg-accent-hover disabled:opacity-50 text-white rounded font-medium transition-colors"
          >
            {isSubmitting ? '正在创建...' : '创建版本'}
          </button>
        </div>
      }
    >
      <form id="evolve-version-form" onSubmit={handleSubmit} className="p-5 space-y-4 text-xs overflow-y-auto flex-1">
        {error && (
          <div className="p-3 bg-danger-soft border border-danger-border rounded-lg flex items-center space-x-2 text-danger-fg">
            <AlertCircle className="w-4 h-4 flex-shrink-0" />
            <span>{error}</span>
          </div>
        )}

        <div className="bg-canvas border border-line p-2.5 rounded-lg flex items-center justify-between font-mono tabular-nums">
          <div className="flex items-center space-x-2">
            <span className="text-ink-muted">预估版本:</span>
            <span className="text-ink font-bold">v{nextId}</span>
          </div>
          <div className="flex items-center space-x-2">
            <span
              className={`text-[10px] px-1.5 py-0.5 rounded font-sans font-medium border ${
                isMergeMode
                  ? 'bg-accent-soft text-accent border-accent-border'
                  : isRootMode
                    ? 'bg-warn-soft text-warn-fg border-warn-border'
                    : 'bg-good-soft text-good-fg border-good-border'
              }`}
            >
              {isMergeMode
                ? `分支合并 (${selectedParents.length})`
                : isRootMode
                  ? isInitialWorkspace
                    ? '初始版本'
                    : '根节点'
                  : '派生版本'}
            </span>
            <span className="text-accent font-bold">{fullVersionIdPreview}</span>
          </div>
        </div>

        <div className="space-y-1">
          <div className="flex items-center justify-between">
            <label className="text-ink font-medium">目录名</label>
            <span className="text-[10px] text-ink-muted">留空自动随机</span>
          </div>
          <div className="flex items-center space-x-1.5">
            <input
              type="text"
              value={name}
              onChange={(e) => {
                nameTouchedRef.current = true;
                setName(e.target.value);
              }}
              placeholder="目录名"
              className="flex-1 bg-canvas border border-line rounded px-2.5 py-1.5 text-xs text-ink font-mono focus:outline-none focus:border-accent"
              autoFocus
            />
            <button
              type="button"
              disabled={isRollingName || isSubmitting}
              onClick={async () => {
                setIsRollingName(true);
                try {
                  const suggested = await api.getRandomVersionName();
                  if (suggested) {
                    nameTouchedRef.current = true;
                    setName(suggested);
                  }
                } catch (err: any) {
                  setError(`生成随机名称失败: ${api.extractErrorMessage(err)}`);
                } finally {
                  setIsRollingName(false);
                }
              }}
              title="换一个随机名称"
              className="px-2 py-1.5 bg-surface border border-line hover:border-accent-border rounded text-ink-secondary hover:text-accent disabled:opacity-50 transition-colors"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${isRollingName ? 'animate-spin' : ''}`} />
            </button>
          </div>
        </div>

        <div className="space-y-2">
          <div className="flex items-center justify-between">
            <div className="flex items-center space-x-2">
              <label className="text-ink font-medium">父版本</label>
              <span className="text-[10px] text-ink-muted font-mono tabular-nums">
                已选 {selectedParents.length} 个
              </span>
            </div>
            {selectedParents.length > 0 && (
              <button
                type="button"
                onClick={() => setSelectedParents([])}
                className="text-[10px] text-ink-muted hover:text-danger-fg transition-colors"
              >
                清空
              </button>
            )}
          </div>

          <div className="p-2 bg-canvas border border-line rounded-lg min-h-[38px] flex flex-wrap items-center gap-1.5 font-mono">
            {selectedParents.length === 0 ? (
              <span className="text-ink-muted text-[11px] font-sans">
                {isInitialWorkspace ? '初始版本（空目录，无父节点）' : '根节点（空目录，无父节点）'}
              </span>
            ) : (
              selectedParents.map((p) => {
                const pMeta = overview?.workspace?.versions[p];
                return (
                  <span
                    key={p}
                    className="inline-flex items-center space-x-1 px-2 py-0.5 rounded bg-accent-soft border border-accent-border text-accent text-[11px]"
                  >
                    <span className="font-semibold">{p}</span>
                    {pMeta?.branch && (
                      <span className="text-[10px] opacity-75">({pMeta.branch})</span>
                    )}
                    <button
                      type="button"
                      onClick={() => toggleParent(p)}
                      className="hover:text-danger-fg rounded-full p-0.5 transition-colors"
                      title="移除此父版本"
                    >
                      <X className="w-2.5 h-2.5" />
                    </button>
                  </span>
                );
              })
            )}
          </div>

          {versionsList.length > 0 && (
            <div className="bg-canvas border border-line rounded-lg overflow-hidden flex flex-col">
              <div className="px-2.5 py-1.5 border-b border-line-muted bg-subtle flex items-center justify-between">
                <input
                  type="text"
                  value={parentSearch}
                  onChange={(e) => setParentSearch(e.target.value)}
                  placeholder="搜索版本或分支..."
                  className="w-full bg-transparent text-xs text-ink placeholder-ink-muted focus:outline-none font-mono"
                />
                {parentSearch && (
                  <button
                    type="button"
                    onClick={() => setParentSearch('')}
                    className="text-ink-muted hover:text-ink ml-1"
                  >
                    <X className="w-3 h-3" />
                  </button>
                )}
              </div>

              <div className="max-h-40 overflow-y-auto divide-y divide-line-muted font-mono text-xs">
                {filteredVersions.length === 0 ? (
                  <div className="p-3 text-center text-ink-muted font-sans text-[11px]">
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
                        className={`w-full p-2 text-left flex items-center justify-between transition-colors ${
                          isChecked
                            ? 'bg-accent-soft text-ink'
                            : 'text-ink-secondary hover:bg-hover hover:text-ink'
                        }`}
                      >
                        <div className="flex items-center space-x-2 truncate pr-2">
                          <div
                            className={`w-3.5 h-3.5 rounded flex items-center justify-center flex-shrink-0 transition-colors ${
                              isChecked
                                ? 'bg-accent text-white'
                                : 'border border-line bg-surface'
                            }`}
                          >
                            {isChecked && <Check className="w-2.5 h-2.5" />}
                          </div>
                          <span className="font-semibold text-ink tabular-nums">{verId}</span>
                          {verMeta?.branch && (
                            <span className="text-[10px] px-1 py-0.5 rounded bg-surface text-ink-muted border border-line">
                              {verMeta.branch}
                            </span>
                          )}
                          {verMeta?.title && (
                            <span className="text-ink-muted font-sans truncate text-[11px]">
                              {verMeta.title}
                            </span>
                          )}
                        </div>
                        {selectedVersionId === verId && (
                          <span className="text-[10px] text-accent font-sans px-1 py-0.5 rounded bg-accent-soft border border-accent-border flex-shrink-0">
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

        {isMergeMode && (
          <div className="p-2.5 bg-canvas border border-accent-border rounded-lg space-y-1.5 font-mono">
            <label className="text-accent font-medium text-[11px] block">
              目录底本（不做自动文本合并）:
            </label>
            <div className="flex flex-wrap gap-1.5">
              {selectedParents.map((p) => (
                <button
                  key={p}
                  type="button"
                  onClick={() => setSeedParent(p)}
                  className={`px-2 py-1 rounded text-xs transition-colors ${
                    seedParent === p
                      ? 'bg-accent text-white font-medium'
                      : 'bg-surface text-ink-muted hover:text-ink border border-line'
                  }`}
                >
                  {p}
                </button>
              ))}
            </div>
          </div>
        )}

        {isSingleParent && (
          <div className="grid grid-cols-2 gap-1 bg-canvas p-1 rounded-lg border border-line">
            <button
              type="button"
              onClick={() => setContentMode('clone')}
              className={`py-1 rounded text-center flex items-center justify-center space-x-1 transition-colors ${
                contentMode === 'clone'
                  ? 'bg-surface text-accent font-medium border border-line shadow-sm'
                  : 'text-ink-muted hover:text-ink border border-transparent'
              }`}
            >
              <Copy className="w-3 h-3" />
              <span>克隆父目录</span>
            </button>
            <button
              type="button"
              onClick={() => setContentMode('empty')}
              className={`py-1 rounded text-center flex items-center justify-center space-x-1 transition-colors ${
                contentMode === 'empty'
                  ? 'bg-surface text-accent font-medium border border-line shadow-sm'
                  : 'text-ink-muted hover:text-ink border border-transparent'
              }`}
            >
              <FilePlus className="w-3 h-3" />
              <span>空目录</span>
            </button>
          </div>
        )}

        <div className="space-y-1.5">
          <label className="text-ink font-medium">目标分支</label>
          <div className="grid grid-cols-2 gap-1 bg-canvas p-1 rounded-lg border border-line">
            <button
              type="button"
              onClick={() => setBranchMode('same')}
              className={`py-1 rounded text-center transition-colors ${
                branchMode === 'same'
                  ? 'bg-surface text-accent font-medium border border-line shadow-sm'
                  : 'text-ink-muted hover:text-ink border border-transparent'
              }`}
            >
              同分支 ({defaultBranch})
            </button>
            <button
              type="button"
              onClick={() => setBranchMode('new')}
              className={`py-1 rounded text-center transition-colors ${
                branchMode === 'new'
                  ? 'bg-surface text-accent font-medium border border-line shadow-sm'
                  : 'text-ink-muted hover:text-ink border border-transparent'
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
              className="w-full mt-1 bg-canvas border border-line rounded px-2.5 py-1 text-xs text-ink font-mono focus:outline-none focus:border-accent"
            />
          )}
        </div>

        <div className="space-y-1">
          <label className="text-ink font-medium">标题</label>
          <input
            type="text"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="标题"
            className="w-full bg-canvas border border-line rounded px-2.5 py-1.5 text-xs text-ink focus:outline-none focus:border-accent"
          />
        </div>

        <div className="space-y-1">
          <label className="text-ink font-medium">说明</label>
          <textarea
            value={summary}
            onChange={(e) => setSummary(e.target.value)}
            rows={2}
            placeholder="说明..."
            className="w-full bg-canvas border border-line rounded px-2.5 py-1.5 text-xs text-ink focus:outline-none focus:border-accent resize-none leading-relaxed font-sans"
          />
        </div>
      </form>
    </ModalShell>
  );
};
