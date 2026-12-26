import React, { useState, useEffect, useRef } from 'react';
import {
  X,
  Copy,
  Check,
  GitFork,
  ArrowLeftRight,
  Lock,
  Unlock,
  Trash2,
  CheckCircle2,
  FileText,
  FileCode,
  Tag,
  Plus,
  Save,
  FileType,
  Image as ImageIcon,
} from 'lucide-react';
import { useWorkspaceStore } from '../store/workspaceStore';
import * as api from '../api/client';
import { FileNode } from '../types';
import { validateVersionName } from '../utils/validation';
import { formatVersionPath } from '../utils/versionUtils';
import { getBranchHexColor } from '../utils/branchColors';

export const VersionDetailSidebar: React.FC = () => {
  const {
    overview,
    selectedVersion,
    selectVersion,
    openDiff,
    setEvolveModalOpen,
    openDeleteModal,
    toggleLock,
    activateVersion,
    loadOverview,
  } = useWorkspaceStore();

  const [files, setFiles] = useState<FileNode[]>([]);
  const [isEditingMeta, setIsEditingMeta] = useState(false);
  const [nameInput, setNameInput] = useState('');
  const [branchInput, setBranchInput] = useState('');
  const [titleInput, setTitleInput] = useState('');
  const [summaryInput, setSummaryInput] = useState('');
  const [editError, setEditError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [newTagInput, setNewTagInput] = useState('');
  const [isAddingTag, setIsAddingTag] = useState(false);
  const [copiedPath, setCopiedPath] = useState(false);
  const [isSavingMeta, setIsSavingMeta] = useState(false);
  const [isUpdatingTag, setIsUpdatingTag] = useState(false);
  const copyTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const selectedId = selectedVersion?.id ?? null;

  useEffect(() => {
    if (!selectedId || !selectedVersion) {
      setFiles([]);
      return;
    }
    let cancelled = false;
    setFiles([]);
    setNameInput(selectedVersion.meta.dir || selectedVersion.id);
    setBranchInput(selectedVersion.meta.branch);
    setTitleInput(selectedVersion.meta.title);
    setSummaryInput(selectedVersion.meta.summary);
    setIsEditingMeta(false);
    setEditError(null);
    setActionError(null);
    setCopiedPath(false);
    setIsAddingTag(false);
    setNewTagInput('');
    setIsSavingMeta(false);
    setIsUpdatingTag(false);
    if (copyTimerRef.current) {
      clearTimeout(copyTimerRef.current);
      copyTimerRef.current = null;
    }

    api
      .getVersionFiles(selectedId)
      .then((list) => {
        if (!cancelled) setFiles(list);
      })
      .catch((err) => {
        if (!cancelled) {
          setActionError(`加载文件列表失败: ${api.extractErrorMessage(err)}`);
        }
      });

    return () => {
      cancelled = true;
      if (copyTimerRef.current) {
        clearTimeout(copyTimerRef.current);
        copyTimerRef.current = null;
      }
    };
    // 仅在切换版本 ID 时重置表单与拉取文件列表，避免后台刷新覆盖未保存编辑
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selectedId]);

  if (!selectedVersion) return null;

  const handleSaveMeta = async () => {
    if (isSavingMeta) return;
    setEditError(null);
    const currentDir = selectedVersion.meta.dir || selectedVersion.id;
    const trimmedDir = nameInput.trim();
    const dirChanged = trimmedDir !== currentDir;
    const branchChanged = branchInput !== selectedVersion.meta.branch;
    if (dirChanged) {
      const nameErr = validateVersionName(trimmedDir, '目录名');
      if (nameErr) {
        setEditError(nameErr);
        return;
      }
    }

    const targetId = selectedVersion.id;
    const epoch = useWorkspaceStore.getState().sessionEpoch;
    const isStale = () => {
      const s = useWorkspaceStore.getState();
      return s.sessionEpoch !== epoch || s.selectedVersionId !== targetId;
    };

    setIsSavingMeta(true);
    try {
      await api.updateVersionMeta(targetId, {
        ...(dirChanged ? { dir: trimmedDir } : {}),
        ...(branchChanged ? { branch: branchInput } : {}),
        title: titleInput.trim(),
        summary: summaryInput.trim(),
      });
      if (isStale()) return;
      setIsEditingMeta(false);
      await loadOverview();
      if (isStale()) return;
      await selectVersion(targetId);
    } catch (err: any) {
      if (!isStale()) setEditError(api.extractErrorMessage(err));
    } finally {
      if (!isStale()) setIsSavingMeta(false);
    }
  };

  const handleAddTag = async () => {
    if (isUpdatingTag || !newTagInput.trim()) return;
    const targetId = selectedVersion.id;
    const epoch = useWorkspaceStore.getState().sessionEpoch;
    const isStale = () => {
      const s = useWorkspaceStore.getState();
      return s.sessionEpoch !== epoch || s.selectedVersionId !== targetId;
    };

    setActionError(null);
    setIsUpdatingTag(true);
    try {
      await api.setTag(newTagInput.trim(), targetId);
      if (isStale()) return;
      setNewTagInput('');
      setIsAddingTag(false);
      await loadOverview();
      if (isStale()) return;
      await selectVersion(targetId);
    } catch (err: any) {
      if (!isStale()) setActionError(`添加标签失败: ${api.extractErrorMessage(err)}`);
    } finally {
      if (!isStale()) setIsUpdatingTag(false);
    }
  };

  const handleDeleteTag = async (tagName: string) => {
    if (isUpdatingTag) return;
    const targetId = selectedVersion.id;
    const epoch = useWorkspaceStore.getState().sessionEpoch;
    const isStale = () => {
      const s = useWorkspaceStore.getState();
      return s.sessionEpoch !== epoch || s.selectedVersionId !== targetId;
    };

    setActionError(null);
    setIsUpdatingTag(true);
    try {
      await api.deleteTag(tagName);
      if (isStale()) return;
      await loadOverview();
      if (isStale()) return;
      await selectVersion(targetId);
    } catch (err: any) {
      if (!isStale()) setActionError(`删除标签失败: ${api.extractErrorMessage(err)}`);
    } finally {
      if (!isStale()) setIsUpdatingTag(false);
    }
  };

  const handleCopyPath = async () => {
    setActionError(null);
    const fullPath = formatVersionPath(
      overview?.workspace_path,
      selectedVersion.meta.dir,
      selectedVersion.id
    );
    try {
      if (!navigator.clipboard?.writeText) {
        throw new Error('剪贴板不可用');
      }
      await navigator.clipboard.writeText(fullPath);
      setCopiedPath(true);
      if (copyTimerRef.current) clearTimeout(copyTimerRef.current);
      copyTimerRef.current = setTimeout(() => {
        setCopiedPath(false);
        copyTimerRef.current = null;
      }, 1500);
    } catch (err: any) {
      setActionError(`复制路径失败: ${err?.message || '剪贴板不可用'}`);
    }
  };

  const getFileIcon = (filePath: string, isBinary: boolean) => {
    if (isBinary && /\.(png|jpe?g|gif|webp|svg)$/i.test(filePath)) {
      return <ImageIcon className="w-3.5 h-3.5 text-ink-muted flex-shrink-0" />;
    }
    if (isBinary || filePath.endsWith('.py')) {
      return <FileCode className="w-3.5 h-3.5 text-ink-muted flex-shrink-0" />;
    }
    if (filePath.endsWith('.yaml') || filePath.endsWith('.yml') || filePath.endsWith('.json')) {
      return <FileType className="w-3.5 h-3.5 text-ink-muted flex-shrink-0" />;
    }
    return <FileText className="w-3.5 h-3.5 text-ink-muted flex-shrink-0" />;
  };

  return (
    <aside className="w-[276px] h-full bg-surface border-l border-line flex flex-col z-10 select-none shrink-0">
      <div className="h-11 px-3 border-b border-line-muted flex items-center justify-between bg-subtle shrink-0">
        <div className="flex items-center space-x-2 truncate">
          <span className="font-mono text-sm font-semibold text-ink tabular-nums">{selectedVersion.id}</span>
          {selectedVersion.meta?.dir && (
            <span className="font-mono text-xs text-ink-muted truncate max-w-[120px]" title={selectedVersion.meta.dir}>
              {selectedVersion.meta.dir}
            </span>
          )}
          {selectedVersion.is_active && (
            <span className="inline-flex items-center space-x-1 text-[10px] text-good-fg bg-good-soft border border-good-border px-1.5 py-0.5 rounded font-mono font-medium shrink-0">
              <span className="w-1.5 h-1.5 rounded-full bg-good-fg" />
              <span>Active</span>
            </span>
          )}
        </div>
        <button
          onClick={() => selectVersion(null)}
          className="p-1 text-ink-muted hover:text-ink hover:bg-hover rounded transition-colors shrink-0"
          title="关闭侧边栏"
        >
          <X className="w-4 h-4" />
        </button>
      </div>

      <div className="flex-1 overflow-y-auto p-3 space-y-3 text-xs text-ink-secondary">
        {actionError && (
          <div className="p-2 bg-danger-soft border border-danger-border rounded text-danger-fg text-[11px]">
            {actionError}
          </div>
        )}

        <div className="space-y-1.5">
          <div className="flex items-center justify-between">
            <span className="text-[10px] font-semibold text-ink-muted uppercase tracking-wider">
              版本描述
            </span>
            {!isEditingMeta ? (
              <button
                onClick={() => {
                  if (selectedVersion.is_locked) return;
                  setNameInput(selectedVersion.meta.dir || selectedVersion.id);
                  setBranchInput(selectedVersion.meta.branch);
                  setTitleInput(selectedVersion.meta.title);
                  setSummaryInput(selectedVersion.meta.summary);
                  setIsEditingMeta(true);
                }}
                disabled={selectedVersion.is_locked}
                title={selectedVersion.is_locked ? '已锁定，请先解锁后再编辑' : '编辑版本元数据'}
                className="text-[11px] text-accent hover:underline disabled:text-ink-muted disabled:opacity-50 disabled:cursor-not-allowed transition-colors"
              >
                编辑
              </button>
            ) : (
              <div className="flex items-center space-x-2">
                <button
                  onClick={() => {
                    setIsEditingMeta(false);
                    setEditError(null);
                  }}
                  className="text-[11px] text-ink-muted hover:text-ink"
                >
                  取消
                </button>
                <button
                  onClick={handleSaveMeta}
                  disabled={isSavingMeta}
                  className="flex items-center space-x-1 text-[11px] text-accent hover:underline disabled:opacity-50 font-medium"
                >
                  <Save className="w-3 h-3" />
                  <span>保存</span>
                </button>
              </div>
            )}
          </div>

          {editError && (
            <div className="p-2 bg-danger-soft border border-danger-border rounded text-danger-fg text-[11px] font-sans">
              {editError}
            </div>
          )}

          {isEditingMeta ? (
            <div className="space-y-2">
              <div>
                <label className="text-[10px] text-ink-muted block mb-0.5 font-mono">目录名</label>
                <input
                  type="text"
                  value={nameInput}
                  onChange={(e) => setNameInput(e.target.value)}
                  className="w-full bg-canvas border border-line rounded px-2.5 py-1 text-xs text-ink focus:outline-none focus:border-accent font-mono"
                  placeholder="目录名"
                />
              </div>
              <div>
                <label htmlFor="meta-branch-select" className="text-[10px] text-ink-muted block mb-0.5">所属分支</label>
                <select
                  id="meta-branch-select"
                  value={branchInput}
                  onChange={(e) => setBranchInput(e.target.value)}
                  className="w-full bg-canvas border border-line rounded px-2.5 py-1 text-xs text-ink focus:outline-none focus:border-accent font-mono"
                >
                  {Array.from(
                    new Set([
                      ...Object.keys(overview?.workspace?.branches ?? {}),
                      selectedVersion.meta.branch,
                    ])
                  ).map((br) => (
                    <option key={br} value={br}>
                      {br}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <label className="text-[10px] text-ink-muted block mb-0.5">标题</label>
                <input
                  type="text"
                  value={titleInput}
                  onChange={(e) => setTitleInput(e.target.value)}
                  className="w-full bg-canvas border border-line rounded px-2.5 py-1 text-xs text-ink focus:outline-none focus:border-accent font-medium"
                  placeholder="标题"
                />
              </div>
              <div>
                <label className="text-[10px] text-ink-muted block mb-0.5">说明</label>
                <textarea
                  value={summaryInput}
                  onChange={(e) => setSummaryInput(e.target.value)}
                  rows={4}
                  className="w-full bg-canvas border border-line rounded px-2.5 py-1.5 text-xs text-ink focus:outline-none focus:border-accent resize-none leading-relaxed font-sans"
                  placeholder="说明..."
                />
              </div>
            </div>
          ) : (
            <div className="bg-canvas p-2.5 rounded-lg border border-line-muted space-y-1">
              <div className="font-semibold text-ink text-xs">{selectedVersion.meta.title}</div>
              <div className="text-ink-muted whitespace-pre-wrap leading-relaxed text-[11px]">
                {selectedVersion.meta.summary || '无描述说明'}
              </div>
            </div>
          )}
        </div>

        <div className="bg-canvas p-2.5 rounded-lg border border-line-muted space-y-1.5 font-mono text-[11px] tabular-nums">
          <div className="flex justify-between items-center">
            <span className="text-ink-muted flex-shrink-0 mr-2">目录</span>
            <span className="text-ink font-semibold truncate text-right">{selectedVersion.meta.dir || selectedVersion.id}</span>
          </div>
          <div className="flex justify-between items-center">
            <span className="text-ink-muted flex-shrink-0 mr-2">所属分支</span>
            <span className="inline-flex items-center gap-1.5 text-ink font-medium truncate">
              <span
                className="w-1.5 h-1.5 rounded-full shrink-0"
                style={{ backgroundColor: getBranchHexColor(selectedVersion.meta.branch) }}
              />
              {selectedVersion.meta.branch}
            </span>
          </div>
          <div className="flex justify-between items-start">
            <span className="text-ink-muted flex-shrink-0 mr-2">父版本</span>
            <span className="text-ink-secondary text-right break-words max-w-[200px]">
              {selectedVersion.meta.parents.length > 0
                ? selectedVersion.meta.parents.join(', ')
                : '根版本'}
            </span>
          </div>
          <div className="flex justify-between items-center">
            <span className="text-ink-muted flex-shrink-0 mr-2">创建时间</span>
            <span className="text-ink-muted text-right">{selectedVersion.meta.created_at}</span>
          </div>
          <div className="flex justify-between items-center">
            <span className="text-ink-muted flex-shrink-0 mr-2">锁定状态</span>
            <span className={selectedVersion.is_locked ? 'text-warn-fg font-semibold' : 'text-ink-muted'}>
              {selectedVersion.is_locked ? '已锁定' : '未锁定'}
            </span>
          </div>
        </div>

        <div className="space-y-1.5">
          <div className="flex items-center justify-between text-[10px]">
            <span className="font-semibold text-ink-muted uppercase tracking-wider">标签</span>
            {!isAddingTag && (
              <button
                onClick={() => setIsAddingTag(true)}
                className="flex items-center space-x-1 text-accent hover:underline text-xs"
              >
                <Plus className="w-3 h-3" />
                <span>添加</span>
              </button>
            )}
          </div>

          <div className="flex flex-wrap gap-1.5">
            {selectedVersion.tags.map((t) => (
              <span
                key={t}
                className="inline-flex items-center bg-subtle text-ink-secondary border border-line px-2 py-0.5 rounded text-[11px] font-mono"
              >
                <Tag className="w-3 h-3 mr-1 text-ink-muted" />
                <span>{t}</span>
                <button
                  onClick={() => handleDeleteTag(t)}
                  disabled={isUpdatingTag}
                  className="ml-1 text-ink-muted hover:text-danger-fg disabled:opacity-40"
                  title="删除标签"
                >
                  ✕
                </button>
              </span>
            ))}
            {selectedVersion.tags.length === 0 && !isAddingTag && (
              <span className="text-[11px] text-ink-muted">暂无标签</span>
            )}
          </div>

          {isAddingTag && (
            <div className="flex items-center space-x-1.5 mt-1">
              <input
                type="text"
                value={newTagInput}
                onChange={(e) => setNewTagInput(e.target.value)}
                placeholder="标签名称"
                className="flex-1 bg-canvas border border-line rounded px-2.5 py-1 text-xs text-ink focus:outline-none focus:border-accent font-mono"
                autoFocus
                onKeyDown={(e) => e.key === 'Enter' && handleAddTag()}
              />
              <button
                onClick={handleAddTag}
                disabled={isUpdatingTag}
                className="px-2.5 py-1 bg-accent hover:bg-accent-hover disabled:opacity-50 text-white rounded text-xs font-medium"
              >
                确认
              </button>
              <button
                onClick={() => setIsAddingTag(false)}
                className="px-2.5 py-1 bg-subtle hover:bg-hover text-ink-secondary border border-line rounded text-xs"
              >
                取消
              </button>
            </div>
          )}
        </div>

        <div className="space-y-1.5">
          <div className="flex items-center justify-between text-[10px]">
            <span className="font-semibold text-ink-muted uppercase tracking-wider tabular-nums">
              文件列表 ({files.length})
            </span>
          </div>
          <div className="bg-canvas border border-line-muted rounded-lg max-h-48 overflow-y-auto divide-y divide-line-muted font-mono text-[11px] tabular-nums">
            {files.map((f) => (
              <div
                key={f.path}
                onClick={() => {
                  if (selectedVersion.meta.parents.length > 0) {
                    openDiff(selectedVersion.meta.parents[0], selectedVersion.id, f.path);
                  } else {
                    openDiff(selectedVersion.id, selectedVersion.id, f.path);
                  }
                }}
                className="px-2.5 py-1.5 flex items-center justify-between hover:bg-hover cursor-pointer group transition-colors"
                title="比对该文件差异"
              >
                <div className="flex items-center space-x-2 truncate">
                  {getFileIcon(f.path, f.is_binary)}
                  <span className="truncate text-ink-secondary group-hover:text-ink transition-colors">{f.path}</span>
                </div>
                <span className="text-[10px] text-ink-muted flex-shrink-0 ml-2">
                  {f.size < 1024 ? `${f.size} B` : `${(f.size / 1024).toFixed(1)} KB`}
                </span>
              </div>
            ))}
          </div>
        </div>
      </div>

      <div className="p-2.5 bg-subtle border-t border-line-muted space-y-1.5 text-xs shrink-0">
        <div className="grid grid-cols-2 gap-1.5">
          <button
            onClick={handleCopyPath}
            className="flex items-center justify-center space-x-1.5 py-1.5 bg-surface hover:bg-hover text-ink-secondary hover:text-ink rounded font-medium border border-line transition-colors"
          >
            {copiedPath ? (
              <>
                <Check className="w-3.5 h-3.5 text-good-fg" />
                <span>已复制</span>
              </>
            ) : (
              <>
                <Copy className="w-3.5 h-3.5 text-ink-muted" />
                <span>复制路径</span>
              </>
            )}
          </button>

          <button
            onClick={() => setEvolveModalOpen(true)}
            className="flex items-center justify-center space-x-1.5 py-1.5 bg-accent hover:bg-accent-hover text-white rounded font-medium transition-colors"
          >
            <GitFork className="w-3.5 h-3.5" />
            <span>新建版本</span>
          </button>

          <button
            onClick={() => {
              if (selectedVersion.meta.parents.length > 0) {
                openDiff(selectedVersion.meta.parents[0], selectedVersion.id);
              } else {
                openDiff(selectedVersion.id, selectedVersion.id);
              }
            }}
            className="flex items-center justify-center space-x-1.5 py-1.5 bg-surface hover:bg-hover text-ink-secondary hover:text-ink rounded font-medium border border-line transition-colors"
          >
            <ArrowLeftRight className="w-3.5 h-3.5 text-ink-muted" />
            <span>比对差异</span>
          </button>

          <button
            onClick={() => toggleLock(selectedVersion.id)}
            className="flex items-center justify-center space-x-1.5 py-1.5 bg-surface hover:bg-hover text-ink-secondary hover:text-ink rounded font-medium border border-line transition-colors"
          >
            {selectedVersion.is_locked ? (
              <>
                <Unlock className="w-3.5 h-3.5 text-ink-muted" />
                <span>解除锁定</span>
              </>
            ) : (
              <>
                <Lock className="w-3.5 h-3.5 text-warn-fg" />
                <span>锁定版本</span>
              </>
            )}
          </button>
        </div>

        {(!selectedVersion.is_active || !selectedVersion.is_locked) && (
          <div
            className={`grid gap-1.5 ${
              !selectedVersion.is_active && !selectedVersion.is_locked ? 'grid-cols-2' : 'grid-cols-1'
            }`}
          >
            {!selectedVersion.is_active && (
              <button
                onClick={() => activateVersion(selectedVersion.id)}
                className="w-full flex items-center justify-center space-x-1 py-1.5 bg-good-soft hover:opacity-90 text-good-fg border border-good-border rounded font-medium transition-opacity"
              >
                <CheckCircle2 className="w-3.5 h-3.5" />
                <span>设为当前</span>
              </button>
            )}

            {!selectedVersion.is_locked && (
              <button
                onClick={() => openDeleteModal(selectedVersion.id)}
                className="w-full flex items-center justify-center space-x-1 py-1.5 bg-danger-soft hover:opacity-90 text-danger-fg border border-danger-border rounded font-medium transition-opacity"
              >
                <Trash2 className="w-3.5 h-3.5" />
                <span>移入回收站</span>
              </button>
            )}
          </div>
        )}
      </div>
    </aside>
  );
};
