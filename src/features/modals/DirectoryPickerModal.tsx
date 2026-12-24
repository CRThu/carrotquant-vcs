import React, { useState, useEffect, useCallback, useRef } from 'react';
import {
  Folder,
  FolderOpen,
  HardDrive,
  ArrowUp,
  RotateCw,
  Check,
  AlertCircle,
  ChevronRight,
} from 'lucide-react';
import * as api from '../../api/client';
import { DirEntryItem } from '../../types';
import { ModalShell } from './ModalShell';
import { useEscapeCapture } from '../../hooks/useEscapeCapture';

interface DirectoryPickerModalProps {
  isOpen: boolean;
  initialPath?: string;
  onClose: () => void;
  onSelect: (path: string) => void;
}

export const DirectoryPickerModal: React.FC<DirectoryPickerModalProps> = ({
  isOpen,
  initialPath,
  onClose,
  onSelect,
}) => {
  const [currentPath, setCurrentPath] = useState('');
  const [parentPath, setParentPath] = useState<string | null>(null);
  const [drives, setDrives] = useState<string[]>([]);
  const [entries, setEntries] = useState<DirEntryItem[]>([]);
  const [manualInput, setManualInput] = useState('');
  const [isLoading, setIsLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selectedEntry, setSelectedEntry] = useState<string | null>(null);
  const requestSeqRef = useRef(0);

  const loadDirectory = useCallback(async (targetPath?: string) => {
    const reqSeq = ++requestSeqRef.current;
    setIsLoading(true);
    setError(null);
    setSelectedEntry(null);
    try {
      const data = await api.browseDirectories(targetPath);
      if (reqSeq !== requestSeqRef.current) return;
      setCurrentPath(data.current_path);
      setParentPath(data.parent_path);
      setDrives(data.drives);
      setEntries(data.entries);
      setManualInput(data.current_path);
    } catch (err: any) {
      if (reqSeq !== requestSeqRef.current) return;
      setError(api.extractErrorMessage(err) || '无法访问该目录');
      if (targetPath) {
        try {
          const fallback = await api.browseDirectories(undefined);
          if (reqSeq !== requestSeqRef.current) return;
          setCurrentPath(fallback.current_path);
          setParentPath(fallback.parent_path);
          setDrives(fallback.drives);
          setEntries(fallback.entries);
          setManualInput(fallback.current_path);
        } catch {
          // 保留原始错误信息
        }
      }
    } finally {
      if (reqSeq === requestSeqRef.current) {
        setIsLoading(false);
      }
    }
  }, []);

  useEffect(() => {
    if (isOpen) {
      loadDirectory(initialPath || undefined);
    }
  }, [isOpen, initialPath, loadDirectory]);

  useEscapeCapture(isOpen, onClose);

  if (!isOpen) return null;

  const handleDriveClick = (drive: string) => {
    loadDirectory(drive.endsWith('/') ? drive : `${drive}\\`);
  };

  const handleGoUp = () => {
    if (parentPath) {
      loadDirectory(parentPath);
    }
  };

  const handleEntryClick = (entry: DirEntryItem) => {
    setSelectedEntry(entry.path);
  };

  const handleEntryDoubleClick = (entry: DirEntryItem) => {
    loadDirectory(entry.path);
  };

  const handleManualSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (manualInput.trim()) {
      loadDirectory(manualInput.trim());
    }
  };

  const handleConfirm = () => {
    const finalPath = selectedEntry || currentPath;
    if (finalPath) {
      onSelect(finalPath);
      onClose();
    }
  };

  const normalizedPath = currentPath.replace(/\\/g, '/');
  const pathParts = normalizedPath.split('/').filter(Boolean);

  return (
    <ModalShell
      title="选择目录"
      icon={
        <div className="p-1 bg-accent-soft border border-accent-border rounded-md text-accent">
          <FolderOpen size={15} />
        </div>
      }
      maxWidthClass="max-w-2xl"
      closeTitle="关闭 (Esc)"
      onClose={onClose}
      footer={
        <div className="flex items-center justify-between">
          <div className="text-xs text-ink-muted truncate max-w-[340px] font-mono">
            <span>路径: </span>
            <span className="text-ink">{selectedEntry || currentPath || '未选择'}</span>
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onClose}
              className="px-3.5 py-1.5 text-xs text-ink-secondary hover:text-ink hover:bg-hover bg-surface border border-line rounded-lg transition-colors"
            >
              取消
            </button>
            <button
              type="button"
              onClick={handleConfirm}
              disabled={isLoading || (!currentPath && !selectedEntry)}
              className="px-4 py-1.5 text-xs font-medium text-white bg-accent hover:bg-accent-hover disabled:opacity-40 rounded-lg transition-colors flex items-center gap-1.5"
            >
              <Check size={14} />
              确认选择
            </button>
          </div>
        </div>
      }
    >
      <div className="p-4 border-b border-line bg-canvas space-y-3">
        {drives.length > 0 && (
          <div className="flex items-center gap-1.5 overflow-x-auto pb-1">
            <span className="text-xs text-ink-muted flex items-center gap-1 shrink-0 mr-1">
              <HardDrive size={13} />
              磁盘:
            </span>
            {drives.map((drive) => {
              const isCurrentDrive = currentPath.toUpperCase().startsWith(drive.toUpperCase());
              return (
                <button
                  key={drive}
                  type="button"
                  onClick={() => handleDriveClick(drive)}
                  className={`px-2.5 py-1 text-xs rounded-md font-mono border transition-colors shrink-0 ${
                    isCurrentDrive
                      ? 'bg-accent-soft border-accent-border text-accent font-medium'
                      : 'bg-surface border-line text-ink-secondary hover:bg-hover'
                  }`}
                >
                  {drive}
                </button>
              );
            })}
          </div>
        )}

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={handleGoUp}
            disabled={!parentPath || isLoading}
            className="p-2 bg-surface hover:bg-hover disabled:opacity-40 border border-line rounded-lg text-ink-secondary transition-colors shrink-0"
            title="上一级目录"
          >
            <ArrowUp size={15} />
          </button>

          <form onSubmit={handleManualSubmit} className="flex-1 flex items-center gap-1.5 min-w-0">
            <div className="relative flex-1">
              <input
                type="text"
                value={manualInput}
                onChange={(e) => setManualInput(e.target.value)}
                placeholder="输入路径..."
                className="w-full bg-surface border border-line focus:border-accent focus:ring-1 focus:ring-accent-border rounded-lg px-3 py-1.5 text-xs text-ink font-mono transition-colors outline-none"
              />
            </div>
            <button
              type="submit"
              disabled={isLoading}
              className="p-2 bg-surface hover:bg-hover text-ink-secondary border border-line rounded-lg transition-colors shrink-0"
              title="刷新/前往"
            >
              <RotateCw size={15} className={isLoading ? 'animate-spin' : ''} />
            </button>
          </form>
        </div>

        <div className="flex items-center gap-1 text-xs text-ink-muted overflow-x-auto py-0.5">
          {(() => {
            const isPosixRoot = normalizedPath.startsWith('/');
            return pathParts.map((part, index) => {
              const joined = pathParts.slice(0, index + 1).join('/');
              const reconstructed = isPosixRoot
                ? `/${joined}`
                : joined + (index === 0 && part.endsWith(':') ? '/' : '');
              const isLast = index === pathParts.length - 1;
              return (
                <React.Fragment key={index}>
                  {index > 0 && <ChevronRight size={12} className="shrink-0 opacity-60" />}
                  <button
                    type="button"
                    onClick={() => loadDirectory(reconstructed)}
                    className={`hover:text-accent transition-colors truncate max-w-[140px] ${
                      isLast ? 'text-ink font-medium' : 'text-ink-muted'
                    }`}
                  >
                    {part}
                  </button>
                </React.Fragment>
              );
            });
          })()}
        </div>
      </div>

      {error && (
        <div className="mx-4 mt-3 p-3 bg-danger-soft border border-danger-border rounded-lg flex items-center gap-2 text-xs text-danger-fg">
          <AlertCircle size={15} className="shrink-0" />
          <span className="truncate">{error}</span>
        </div>
      )}

      <div className="flex-1 overflow-y-auto p-3 space-y-1 min-h-[220px] max-h-[360px] bg-surface">
        {isLoading ? (
          <div className="flex flex-col items-center justify-center h-48 text-ink-muted gap-2">
            <RotateCw size={20} className="animate-spin text-accent" />
            <span className="text-xs">加载中...</span>
          </div>
        ) : entries.length === 0 ? (
          <div className="flex flex-col items-center justify-center h-48 text-ink-muted gap-2">
            <Folder size={28} className="opacity-40 stroke-[1.5]" />
            <span className="text-xs">无子文件夹</span>
          </div>
        ) : (
          entries.map((entry) => {
            const isSelected = selectedEntry === entry.path;
            return (
              <div
                key={entry.path}
                onClick={() => handleEntryClick(entry)}
                onDoubleClick={() => handleEntryDoubleClick(entry)}
                className={`flex items-center justify-between px-3 py-2 rounded-lg cursor-pointer transition-colors text-xs select-none ${
                  isSelected
                    ? 'bg-accent-soft border border-accent-border text-accent font-medium'
                    : 'hover:bg-hover border border-transparent text-ink-secondary'
                }`}
              >
                <div className="flex items-center gap-2.5 truncate min-w-0">
                  <Folder size={16} className={isSelected ? 'text-accent shrink-0' : 'text-ink-muted shrink-0'} />
                  <span className="font-mono truncate">{entry.name}</span>
                </div>
              </div>
            );
          })
        )}
      </div>
    </ModalShell>
  );
};
