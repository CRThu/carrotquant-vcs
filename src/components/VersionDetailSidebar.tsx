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
    setNameInput(selectedVersion.meta.name || selectedVersion.id);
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
    const nameErr = validateVersionName(nameInput, '策略目录名称');
    if (nameErr) {
      setEditError(nameErr);
      return;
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
        name: nameInput.trim(),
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
      selectedVersion.meta.name,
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
    if (isBinary) {
      if (/\.(png|jpe?g|gif|webp|svg)$/i.test(filePath)) {
        return <ImageIcon className="w-3.5 h-3.5 text-amber-400 flex-shrink-0" />;
      }
      return <FileCode className="w-3.5 h-3.5 text-purple-400 flex-shrink-0" />;
    }
    if (filePath.endsWith('.py')) {
      return <FileCode className="w-3.5 h-3.5 text-sky-400 flex-shrink-0" />;
    }
    if (filePath.endsWith('.yaml') || filePath.endsWith('.yml') || filePath.endsWith('.json')) {
      return <FileType className="w-3.5 h-3.5 text-emerald-400 flex-shrink-0" />;
    }
    return <FileText className="w-3.5 h-3.5 text-slate-400 flex-shrink-0" />;
  };

  return (
    <aside className="w-[330px] h-full bg-[#111827] border-l border-[#1e293b] flex flex-col z-10 select-none">
      {/* 顶栏 */}
      <div className="h-13 px-4 border-b border-[#1e293b] flex items-center justify-between bg-[#161f30]">
        <div className="flex items-center space-x-2 truncate">
          <span className="font-mono text-sm font-semibold text-slate-100">{selectedVersion.id}</span>
          {selectedVersion.meta?.name && (
            <span className="font-mono text-xs text-slate-400 truncate max-w-[130px]" title={selectedVersion.meta.name}>
              {selectedVersion.meta.name}
            </span>
          )}
          {selectedVersion.is_active && (
            <span className="inline-flex items-center space-x-1 text-[10px] text-emerald-400 bg-emerald-950/70 border border-emerald-800/80 px-1.5 py-0.5 rounded font-mono font-medium shrink-0">
              <span className="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse-subtle" />
              <span>Active</span>
            </span>
          )}
        </div>
        <button
          onClick={() => selectVersion(null)}
          className="p-1 text-slate-400 hover:text-slate-200 hover:bg-slate-800 rounded transition-colors shrink-0"
          title="关闭侧边栏"
        >
          <X className="w-4 h-4" />
        </button>
      </div>

      {/* 内容区域 */}
      <div className="flex-1 overflow-y-auto p-4 space-y-4 text-xs text-slate-300">
        {actionError && (
          <div className="p-2 bg-rose-950/60 border border-rose-800/80 rounded text-rose-300 text-[11px]">
            {actionError}
          </div>
        )}
        {/* 版本描述 */}
        <div className="space-y-1.5">
          <div className="flex items-center justify-between">
            <span className="text-[10px] font-semibold text-slate-400 uppercase tracking-wider">
              版本描述
            </span>
            {!isEditingMeta ? (
              <button
                onClick={() => {
                  if (selectedVersion.is_locked) return;
                  setNameInput(selectedVersion.meta.name || selectedVersion.id);
                  setTitleInput(selectedVersion.meta.title);
                  setSummaryInput(selectedVersion.meta.summary);
                  setIsEditingMeta(true);
                }}
                disabled={selectedVersion.is_locked}
                title={selectedVersion.is_locked ? '已锁定，请先解锁后再编辑' : '编辑版本元数据'}
                className="text-[11px] text-emerald-400 hover:text-emerald-300 disabled:text-slate-600 disabled:cursor-not-allowed transition-colors"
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
                  className="text-[11px] text-slate-400 hover:text-slate-200"
                >
                  取消
                </button>
                <button
                  onClick={handleSaveMeta}
                  disabled={isSavingMeta}
                  className="flex items-center space-x-1 text-[11px] text-emerald-400 hover:text-emerald-300 disabled:opacity-50 font-medium"
                >
                  <Save className="w-3 h-3" />
                  <span>保存</span>
                </button>
              </div>
            )}
          </div>

          {editError && (
            <div className="p-2 bg-rose-950/60 border border-rose-800/80 rounded text-rose-300 text-[11px] font-sans">
              {editError}
            </div>
          )}

          {isEditingMeta ? (
            <div className="space-y-2">
              <div>
                <label className="text-[10px] text-slate-400 block mb-0.5 font-mono">策略名称</label>
                <input
                  type="text"
                  value={nameInput}
                  onChange={(e) => setNameInput(e.target.value)}
                  className="w-full bg-[#0b0f19] border border-slate-700 rounded px-2.5 py-1 text-xs text-slate-100 focus:outline-none focus:border-emerald-500 font-mono"
                  placeholder="策略名称"
                />
              </div>
              <div>
                <label className="text-[10px] text-slate-400 block mb-0.5">版本标题</label>
                <input
                  type="text"
                  value={titleInput}
                  onChange={(e) => setTitleInput(e.target.value)}
                  className="w-full bg-[#0b0f19] border border-slate-700 rounded px-2.5 py-1 text-xs text-slate-100 focus:outline-none focus:border-emerald-500 font-medium"
                  placeholder="版本标题"
                />
              </div>
              <div>
                <label className="text-[10px] text-slate-400 block mb-0.5">演进说明</label>
                <textarea
                  value={summaryInput}
                  onChange={(e) => setSummaryInput(e.target.value)}
                  rows={4}
                  className="w-full bg-[#0b0f19] border border-slate-700 rounded px-2.5 py-1.5 text-xs text-slate-200 focus:outline-none focus:border-emerald-500 resize-none leading-relaxed font-sans"
                  placeholder="版本描述..."
                />
              </div>
            </div>
          ) : (
            <div className="bg-[#0b0f19] p-3 rounded-lg border border-[#1e293b] space-y-1">
              <div className="font-semibold text-slate-100 text-xs">{selectedVersion.meta.title}</div>
              <div className="text-slate-400 whitespace-pre-wrap leading-relaxed text-[11px]">
                {selectedVersion.meta.summary || '无描述说明'}
              </div>
            </div>
          )}
        </div>

        {/* 拓扑属性 */}
        <div className="bg-[#0b0f19] p-3 rounded-lg border border-[#1e293b] space-y-2 font-mono text-[11px]">
          <div className="flex justify-between items-center">
            <span className="text-slate-500 flex-shrink-0 mr-2">策略目录</span>
            <span className="text-slate-200 font-semibold truncate text-right">{selectedVersion.meta.name || selectedVersion.id}</span>
          </div>
          <div className="flex justify-between items-center">
            <span className="text-slate-500 flex-shrink-0 mr-2">所属分支</span>
            <span className="text-emerald-400 font-semibold truncate text-right">{selectedVersion.meta.branch}</span>
          </div>
          <div className="flex justify-between items-start">
            <span className="text-slate-500 flex-shrink-0 mr-2">父版本</span>
            <span className="text-slate-300 text-right break-words max-w-[220px]">
              {selectedVersion.meta.parents.length > 0
                ? selectedVersion.meta.parents.join(', ')
                : '根版本'}
            </span>
          </div>
          <div className="flex justify-between items-center">
            <span className="text-slate-500 flex-shrink-0 mr-2">创建时间</span>
            <span className="text-slate-400 text-right">{selectedVersion.meta.created_at}</span>
          </div>
          <div className="flex justify-between items-center">
            <span className="text-slate-500 flex-shrink-0 mr-2">锁定状态</span>
            <span className={selectedVersion.is_locked ? 'text-amber-400 font-semibold' : 'text-slate-400'}>
              {selectedVersion.is_locked ? '已锁定' : '未锁定'}
            </span>
          </div>
        </div>

        {/* 标签 */}
        <div className="space-y-1.5">
          <div className="flex items-center justify-between text-[10px]">
            <span className="font-semibold text-slate-400 uppercase tracking-wider">标签</span>
            {!isAddingTag && (
              <button
                onClick={() => setIsAddingTag(true)}
                className="flex items-center space-x-1 text-emerald-400 hover:text-emerald-300 text-xs"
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
                className="inline-flex items-center bg-slate-800/90 text-amber-300 border border-amber-800/60 px-2 py-0.5 rounded text-[11px] font-mono"
              >
                <Tag className="w-3 h-3 mr-1 text-amber-400" />
                <span>{t}</span>
                <button
                  onClick={() => handleDeleteTag(t)}
                  disabled={isUpdatingTag}
                  className="ml-1 text-slate-500 hover:text-rose-400 disabled:opacity-40"
                  title="删除标签"
                >
                  ✕
                </button>
              </span>
            ))}
            {selectedVersion.tags.length === 0 && !isAddingTag && (
              <span className="text-[11px] text-slate-500">暂无标签</span>
            )}
          </div>

          {isAddingTag && (
            <div className="flex items-center space-x-1.5 mt-1">
              <input
                type="text"
                value={newTagInput}
                onChange={(e) => setNewTagInput(e.target.value)}
                placeholder="标签名称"
                className="flex-1 bg-[#0b0f19] border border-slate-700 rounded px-2.5 py-1 text-xs text-slate-200 focus:outline-none focus:border-emerald-500 font-mono"
                autoFocus
                onKeyDown={(e) => e.key === 'Enter' && handleAddTag()}
              />
              <button
                onClick={handleAddTag}
                disabled={isUpdatingTag}
                className="px-2.5 py-1 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white rounded text-xs font-medium"
              >
                确认
              </button>
              <button
                onClick={() => setIsAddingTag(false)}
                className="px-2.5 py-1 bg-slate-800 hover:bg-slate-700 text-slate-400 rounded text-xs"
              >
                取消
              </button>
            </div>
          )}
        </div>

        {/* 文件列表 */}
        <div className="space-y-1.5">
          <div className="flex items-center justify-between text-[10px]">
            <span className="font-semibold text-slate-400 uppercase tracking-wider">
              文件列表 ({files.length})
            </span>
          </div>
          <div className="bg-[#0b0f19] border border-[#1e293b] rounded-lg max-h-48 overflow-y-auto divide-y divide-slate-800/60 font-mono text-[11px]">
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
                className="px-2.5 py-1.5 flex items-center justify-between hover:bg-slate-800/80 cursor-pointer group transition-colors"
                title="比对该文件差异"
              >
                <div className="flex items-center space-x-2 truncate">
                  {getFileIcon(f.path, f.is_binary)}
                  <span className="truncate text-slate-300 group-hover:text-white transition-colors">{f.path}</span>
                </div>
                <span className="text-[10px] text-slate-500 font-mono flex-shrink-0 ml-2">
                  {f.size < 1024 ? `${f.size} B` : `${(f.size / 1024).toFixed(1)} KB`}
                </span>
              </div>
            ))}
          </div>
        </div>
      </div>

      {/* 底部操作栏 */}
      <div className="p-3 bg-[#161f30] border-t border-[#1e293b] space-y-2 text-xs">
        <div className="grid grid-cols-2 gap-2">
          <button
            onClick={handleCopyPath}
            className="flex items-center justify-center space-x-1.5 py-1.5 bg-slate-800 hover:bg-slate-700 text-slate-200 rounded font-medium border border-slate-700/60 transition-colors"
          >
            {copiedPath ? (
              <>
                <Check className="w-3.5 h-3.5 text-emerald-400" />
                <span>已复制</span>
              </>
            ) : (
              <>
                <Copy className="w-3.5 h-3.5 text-sky-400" />
                <span>复制路径</span>
              </>
            )}
          </button>

          <button
            onClick={() => setEvolveModalOpen(true)}
            className="flex items-center justify-center space-x-1.5 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded font-medium transition-colors shadow-sm"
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
            className="flex items-center justify-center space-x-1.5 py-1.5 bg-slate-800 hover:bg-slate-700 text-slate-200 rounded font-medium border border-slate-700/60 transition-colors"
          >
            <ArrowLeftRight className="w-3.5 h-3.5 text-amber-400" />
            <span>比对差异</span>
          </button>

          <button
            onClick={() => toggleLock(selectedVersion.id)}
            className="flex items-center justify-center space-x-1.5 py-1.5 bg-slate-800 hover:bg-slate-700 text-slate-200 rounded font-medium border border-slate-700/60 transition-colors"
          >
            {selectedVersion.is_locked ? (
              <>
                <Unlock className="w-3.5 h-3.5 text-slate-400" />
                <span>解除锁定</span>
              </>
            ) : (
              <>
                <Lock className="w-3.5 h-3.5 text-amber-400" />
                <span>锁定版本</span>
              </>
            )}
          </button>
        </div>

        {!selectedVersion.is_active && (
          <button
            onClick={() => activateVersion(selectedVersion.id)}
            className="w-full flex items-center justify-center space-x-1.5 py-1.5 bg-emerald-950/60 hover:bg-emerald-900/80 text-emerald-300 border border-emerald-800/80 rounded font-medium transition-colors"
          >
            <CheckCircle2 className="w-3.5 h-3.5" />
            <span>设为当前</span>
          </button>
        )}

        {!selectedVersion.is_locked && (
          <button
            onClick={() => openDeleteModal(selectedVersion.id)}
            className="w-full flex items-center justify-center space-x-1.5 py-1.5 bg-rose-950/40 hover:bg-rose-900/60 text-rose-300 border border-rose-800/60 rounded font-medium transition-colors"
          >
            <Trash2 className="w-3.5 h-3.5" />
            <span>移入回收站</span>
          </button>
        )}
      </div>
    </aside>
  );
};

