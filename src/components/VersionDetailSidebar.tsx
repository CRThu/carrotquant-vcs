import React, { useState, useEffect } from 'react';
import {
  X,
  Code2,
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
} from 'lucide-react';
import { useWorkspaceStore } from '../store/workspaceStore';
import * as api from '../api/client';
import { FileNode } from '../types';

export const VersionDetailSidebar: React.FC = () => {
  const {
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
  const [titleInput, setTitleInput] = useState('');
  const [summaryInput, setSummaryInput] = useState('');
  const [newTagInput, setNewTagInput] = useState('');
  const [isAddingTag, setIsAddingTag] = useState(false);

  useEffect(() => {
    if (selectedVersion) {
      setTitleInput(selectedVersion.meta.title);
      setSummaryInput(selectedVersion.meta.summary);
      setIsEditingMeta(false);

      api
        .getVersionFiles(selectedVersion.id)
        .then(setFiles)
        .catch((err) => console.error('加载文件树失败:', err));
    }
  }, [selectedVersion]);

  if (!selectedVersion) return null;

  const handleSaveMeta = async () => {
    try {
      await api.updateVersionMeta(selectedVersion.id, {
        title: titleInput,
        summary: summaryInput,
      });
      setIsEditingMeta(false);
      await loadOverview();
      await selectVersion(selectedVersion.id);
    } catch (err: any) {
      console.error('保存元数据失败:', err);
    }
  };

  const handleAddTag = async () => {
    if (!newTagInput.trim()) return;
    try {
      await api.setTag(newTagInput.trim(), selectedVersion.id);
      setNewTagInput('');
      setIsAddingTag(false);
      await loadOverview();
      await selectVersion(selectedVersion.id);
    } catch (err: any) {
      console.error('添加标签失败:', err);
    }
  };

  const handleDeleteTag = async (tagName: string) => {
    try {
      await api.deleteTag(tagName);
      await loadOverview();
      await selectVersion(selectedVersion.id);
    } catch (err: any) {
      console.error('删除标签失败:', err);
    }
  };

  return (
    <aside className="w-80 h-full bg-[#111827] border-l border-[#1e293b] flex flex-col z-10 select-none">
      {/* 顶栏 */}
      <div className="h-12 px-4 border-b border-[#1e293b] flex items-center justify-between bg-[#182234]">
        <div className="flex items-center space-x-2">
          <span className="font-mono text-sm font-bold text-slate-100">{selectedVersion.id}</span>
          {selectedVersion.is_active && (
            <span className="text-[10px] text-emerald-400 bg-emerald-950/80 border border-emerald-800 px-1.5 py-0.2 rounded font-mono">
              Active
            </span>
          )}
        </div>
        <button
          onClick={() => selectVersion(null)}
          className="p-1 text-slate-400 hover:text-slate-200 hover:bg-slate-700/60 rounded"
        >
          <X className="w-4 h-4" />
        </button>
      </div>

      {/* 内容区域 */}
      <div className="flex-1 overflow-y-auto p-4 space-y-4 text-xs text-slate-300">
        {/* 元信息 */}
        <div className="space-y-2">
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-semibold text-slate-400 uppercase tracking-wider">
              策略描述
            </span>
            {!isEditingMeta ? (
              <button
                onClick={() => setIsEditingMeta(true)}
                className="text-[11px] text-emerald-400 hover:underline"
              >
                编辑
              </button>
            ) : (
              <button
                onClick={handleSaveMeta}
                className="flex items-center space-x-1 text-[11px] text-emerald-400 hover:text-emerald-300"
              >
                <Save className="w-3 h-3" />
                <span>保存</span>
              </button>
            )}
          </div>

          {isEditingMeta ? (
            <div className="space-y-2">
              <input
                type="text"
                value={titleInput}
                onChange={(e) => setTitleInput(e.target.value)}
                className="w-full bg-[#0b0f19] border border-slate-700 rounded px-2.5 py-1 text-xs text-slate-100 focus:outline-none focus:border-emerald-500 font-medium"
                placeholder="策略标题"
              />
              <textarea
                value={summaryInput}
                onChange={(e) => setSummaryInput(e.target.value)}
                rows={4}
                className="w-full bg-[#0b0f19] border border-slate-700 rounded px-2.5 py-1.5 text-xs text-slate-200 focus:outline-none focus:border-emerald-500 resize-none leading-relaxed font-sans"
                placeholder="说明参数、因子设计或逻辑变更..."
              />
            </div>
          ) : (
            <div className="bg-[#0b0f19] p-2.5 rounded border border-[#1e293b] space-y-1">
              <div className="font-semibold text-slate-100">{selectedVersion.meta.title}</div>
              <div className="text-slate-400 whitespace-pre-wrap leading-relaxed">
                {selectedVersion.meta.summary || '无描述说明'}
              </div>
            </div>
          )}
        </div>

        {/* 拓扑属性 */}
        <div className="bg-[#0b0f19] p-2.5 rounded border border-[#1e293b] space-y-2 font-mono text-[11px]">
          <div className="flex justify-between">
            <span className="text-slate-500">所属分支:</span>
            <span className="text-emerald-400">{selectedVersion.meta.branch}</span>
          </div>
          <div className="flex justify-between">
            <span className="text-slate-500">父版本:</span>
            <span className="text-slate-300">
              {selectedVersion.meta.parents.length > 0
                ? selectedVersion.meta.parents.join(', ')
                : '根节点 (None)'}
            </span>
          </div>
          <div className="flex justify-between">
            <span className="text-slate-500">创建时间:</span>
            <span className="text-slate-400">{selectedVersion.meta.created_at}</span>
          </div>
          <div className="flex justify-between">
            <span className="text-slate-500">锁定状态:</span>
            <span className={selectedVersion.is_locked ? 'text-amber-400' : 'text-slate-400'}>
              {selectedVersion.is_locked ? '已锁定 (.lock)' : '未锁定'}
            </span>
          </div>
        </div>

        {/* 业务标签 */}
        <div className="space-y-1.5">
          <div className="flex items-center justify-between text-[11px]">
            <span className="font-semibold text-slate-400 uppercase tracking-wider">业务标签</span>
            {!isAddingTag && (
              <button
                onClick={() => setIsAddingTag(true)}
                className="flex items-center space-x-1 text-emerald-400 hover:text-emerald-300"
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
                className="inline-flex items-center bg-slate-800 text-amber-300 border border-amber-800/60 px-2 py-0.5 rounded text-[11px] font-mono"
              >
                <Tag className="w-3 h-3 mr-1" />
                <span>{t}</span>
                <button
                  onClick={() => handleDeleteTag(t)}
                  className="ml-1 text-slate-500 hover:text-rose-400"
                >
                  ✕
                </button>
              </span>
            ))}
          </div>

          {isAddingTag && (
            <div className="flex items-center space-x-1 mt-1">
              <input
                type="text"
                value={newTagInput}
                onChange={(e) => setNewTagInput(e.target.value)}
                placeholder="如 production..."
                className="flex-1 bg-[#0b0f19] border border-slate-700 rounded px-2 py-1 text-xs text-slate-200 focus:outline-none focus:border-emerald-500 font-mono"
              />
              <button
                onClick={handleAddTag}
                className="px-2 py-1 bg-emerald-600 hover:bg-emerald-500 text-white rounded text-xs"
              >
                确认
              </button>
              <button
                onClick={() => setIsAddingTag(false)}
                className="px-2 py-1 bg-slate-800 hover:bg-slate-700 text-slate-400 rounded text-xs"
              >
                取消
              </button>
            </div>
          )}
        </div>

        {/* 物理文件列表 */}
        <div className="space-y-1.5">
          <span className="text-[11px] font-semibold text-slate-400 uppercase tracking-wider">
            文件结构 ({files.length})
          </span>
          <div className="bg-[#0b0f19] border border-[#1e293b] rounded max-h-48 overflow-y-auto divide-y divide-slate-800/60 font-mono text-[11px]">
            {files.map((f) => (
              <div
                key={f.path}
                onClick={() => {
                  if (selectedVersion.meta.parents.length > 0) {
                    openDiff(selectedVersion.meta.parents[0], selectedVersion.id, f.path);
                  }
                }}
                className="px-2.5 py-1.5 flex items-center justify-between hover:bg-slate-800/80 cursor-pointer group transition-colors"
                title="比对差异"
              >
                <div className="flex items-center space-x-1.5 truncate">
                  {f.is_binary ? (
                    <FileCode className="w-3.5 h-3.5 text-purple-400 flex-shrink-0" />
                  ) : (
                    <FileText className="w-3.5 h-3.5 text-sky-400 flex-shrink-0" />
                  )}
                  <span className="truncate text-slate-300 group-hover:text-white">{f.path}</span>
                </div>
                <span className="text-[10px] text-slate-500">{(f.size / 1024).toFixed(1)}k</span>
              </div>
            ))}
          </div>
        </div>
      </div>

      {/* 底部操作栏 */}
      <div className="p-3 bg-[#182234] border-t border-[#1e293b] grid grid-cols-2 gap-2 text-xs">
        <button
          onClick={() => api.openSystemTarget('ide', selectedVersion.id)}
          className="flex items-center justify-center space-x-1.5 py-2 bg-slate-800 hover:bg-slate-700 text-slate-200 rounded font-medium transition-colors"
        >
          <Code2 className="w-3.5 h-3.5 text-sky-400" />
          <span>IDE</span>
        </button>

        <button
          onClick={() => setEvolveModalOpen(true)}
          className="flex items-center justify-center space-x-1.5 py-2 bg-emerald-600 hover:bg-emerald-500 text-white rounded font-medium transition-colors"
        >
          <GitFork className="w-3.5 h-3.5" />
          <span>新建派生</span>
        </button>

        <button
          onClick={() => {
            if (selectedVersion.meta.parents.length > 0) {
              openDiff(selectedVersion.meta.parents[0], selectedVersion.id);
            } else {
              openDiff(selectedVersion.id, selectedVersion.id);
            }
          }}
          className="flex items-center justify-center space-x-1.5 py-2 bg-slate-800 hover:bg-slate-700 text-slate-200 rounded font-medium transition-colors"
        >
          <ArrowLeftRight className="w-3.5 h-3.5 text-amber-400" />
          <span>比对差异</span>
        </button>

        <button
          onClick={() => toggleLock(selectedVersion.id)}
          className="flex items-center justify-center space-x-1.5 py-2 bg-slate-800 hover:bg-slate-700 text-slate-200 rounded font-medium transition-colors"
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

        {!selectedVersion.is_active && (
          <button
            onClick={() => activateVersion(selectedVersion.id)}
            className="col-span-2 flex items-center justify-center space-x-1.5 py-1.5 bg-emerald-950/60 hover:bg-emerald-900/80 text-emerald-300 border border-emerald-800/80 rounded font-medium transition-colors"
          >
            <CheckCircle2 className="w-3.5 h-3.5" />
            <span>设为活动版本 (Activate)</span>
          </button>
        )}

        {!selectedVersion.is_locked && (
          <button
            onClick={() => openDeleteModal(selectedVersion.id)}
            className="col-span-2 flex items-center justify-center space-x-1.5 py-1.5 bg-rose-950/40 hover:bg-rose-900/60 text-rose-300 border border-rose-800/60 rounded font-medium transition-colors"
          >
            <Trash2 className="w-3.5 h-3.5" />
            <span>移入回收站</span>
          </button>
        )}
      </div>
    </aside>
  );
};
