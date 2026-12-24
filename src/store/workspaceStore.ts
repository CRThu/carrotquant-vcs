import { create } from 'zustand';
import {
  DiffResponse,
  VersionDetail,
  WorkspaceOverview,
} from '../types';
import * as api from '../api/client';
import { registerBranches, resetBranchColorRegistry } from '../utils/branchColors';

export type DiffMode = 'source' | 'table' | 'image';

interface WorkspaceState {
  // 会话世代：工作区切换/关闭时递增，统一作废所有在途请求
  sessionEpoch: number;

  // 工作区状态
  overview: WorkspaceOverview | null;
  isLoading: boolean;
  error: string | null;
  searchQuery: string;

  // 选中节点与版本
  selectedVersionId: string | null;
  selectedVersion: VersionDetail | null;
  lockingIds: Record<string, boolean>;

  // 差异比对视窗状态
  isDiffOpen: boolean;
  diffBaseId: string | null;
  diffTargetId: string | null;
  diffMode: DiffMode;
  diffData: DiffResponse | null;
  selectedDiffFile: string | null;
  isDiffLoading: boolean;

  // 弹窗状态
  isEvolveModalOpen: boolean;
  isTrashModalOpen: boolean;
  isSettingsModalOpen: boolean;
  isDeleteModalOpen: boolean;
  versionToDelete: string | null;
  deleteError: string | null;
  isDeleting: boolean;

  // Actions
  clearError: () => void;
  loadOverview: () => Promise<void>;
  openWorkspace: (path: string) => Promise<WorkspaceOverview | null>;
  closeWorkspace: () => Promise<void>;
  removeRecentWorkspace: (path?: string, cleanInvalid?: boolean) => Promise<void>;
  reindex: () => Promise<void>;
  setSearchQuery: (q: string) => void;
  selectVersion: (id: string | null) => Promise<void>;
  activateVersion: (id: string) => Promise<void>;
  toggleLock: (id: string) => Promise<void>;

  // Diff Actions
  openDiff: (base: string, target: string, path?: string) => Promise<void>;
  closeDiff: () => void;
  setDiffMode: (mode: DiffMode) => void;
  selectDiffFile: (path: string) => Promise<void>;

  // Modal Actions
  setEvolveModalOpen: (open: boolean) => void;
  setTrashModalOpen: (open: boolean) => void;
  setSettingsModalOpen: (open: boolean) => void;
  openDeleteModal: (id: string) => void;
  closeDeleteModal: () => void;
  confirmDelete: () => Promise<void>;
}

let selectVersionSeq = 0;
let diffRequestSeq = 0;
let workspaceRequestSeq = 0;

// 切换或关闭工作区时统一重置所有瞬态子状态，杜绝跨工作区串状态/串弹窗
const TRANSIENT_RESET = {
  searchQuery: '',
  selectedVersionId: null,
  selectedVersion: null,
  lockingIds: {} as Record<string, boolean>,
  isDiffOpen: false,
  diffBaseId: null,
  diffTargetId: null,
  diffMode: 'source' as DiffMode,
  diffData: null,
  selectedDiffFile: null,
  isDiffLoading: false,
  isEvolveModalOpen: false,
  isTrashModalOpen: false,
  isSettingsModalOpen: false,
  isDeleteModalOpen: false,
  versionToDelete: null,
  deleteError: null,
  isDeleting: false,
};

export const useWorkspaceStore = create<WorkspaceState>((set, get) => ({
  sessionEpoch: 0,
  overview: null,
  isLoading: false,
  error: null,
  ...TRANSIENT_RESET,

  clearError: () => set({ error: null }),

  loadOverview: async () => {
    workspaceRequestSeq += 1;
    const reqSeq = workspaceRequestSeq;
    const epoch = get().sessionEpoch;
    // 保留启动阶段写入且尚未被用户关闭的预览 Cookie 失败提示，避免首屏加载将其抹除
    set((state) => {
      const sessionErr = api.getPreviewSessionError();
      return {
        isLoading: true,
        error: state.error && state.error === sessionErr ? state.error : null,
      };
    });
    try {
      const overview = await api.getWorkspaceOverview();
      if (reqSeq !== workspaceRequestSeq || epoch !== get().sessionEpoch) return;
      if (overview.workspace?.branches) {
        registerBranches(Object.keys(overview.workspace.branches));
      }
      set({ overview, isLoading: false });

      // 如果有激活版本但尚未选中，默认选中激活版本
      const currentSelected = get().selectedVersionId;
      if (!currentSelected && overview.workspace?.active_version) {
        get().selectVersion(overview.workspace.active_version);
      }
    } catch (err: any) {
      if (reqSeq !== workspaceRequestSeq || epoch !== get().sessionEpoch) return;
      set({ error: api.extractErrorMessage(err), isLoading: false });
    }
  },

  openWorkspace: async (path: string) => {
    workspaceRequestSeq += 1;
    const reqSeq = workspaceRequestSeq;
    set({ isLoading: true, error: null });
    try {
      const overview = await api.openWorkspace(path);
      if (reqSeq !== workspaceRequestSeq) {
        return null;
      }
      selectVersionSeq += 1;
      diffRequestSeq += 1;
      resetBranchColorRegistry();
      if (overview.workspace?.branches) {
        registerBranches(Object.keys(overview.workspace.branches));
      }
      set((state) => ({
        sessionEpoch: state.sessionEpoch + 1,
        overview,
        isLoading: false,
        ...TRANSIENT_RESET,
      }));
      return overview;
    } catch (err: any) {
      const msg = api.extractErrorMessage(err);
      if (reqSeq === workspaceRequestSeq) {
        set({ error: msg, isLoading: false });
      }
      throw new Error(msg);
    }
  },

  closeWorkspace: async () => {
    workspaceRequestSeq += 1;
    const reqSeq = workspaceRequestSeq;
    set({ isLoading: true, error: null });
    try {
      const overview = await api.closeWorkspace();
      if (reqSeq !== workspaceRequestSeq) return;
      selectVersionSeq += 1;
      diffRequestSeq += 1;
      resetBranchColorRegistry();
      set((state) => ({
        sessionEpoch: state.sessionEpoch + 1,
        overview,
        isLoading: false,
        ...TRANSIENT_RESET,
      }));
    } catch (err: any) {
      if (reqSeq !== workspaceRequestSeq) return;
      set({ error: api.extractErrorMessage(err), isLoading: false });
    }
  },

  removeRecentWorkspace: async (path?: string, cleanInvalid?: boolean) => {
    try {
      const updated = await api.removeRecentWorkspace(path, cleanInvalid);
      const currentOverview = get().overview;
      if (currentOverview) {
        set({
          overview: {
            ...currentOverview,
            recent_workspaces: updated,
          },
        });
      }
    } catch (err: any) {
      set({ error: api.extractErrorMessage(err) });
    }
  },

  reindex: async () => {
    const epoch = get().sessionEpoch;
    set({ isLoading: true, error: null });
    try {
      await api.reindexWorkspace();
      if (epoch !== get().sessionEpoch) return;
      await get().loadOverview();
    } catch (err: any) {
      if (epoch === get().sessionEpoch) {
        set({ error: api.extractErrorMessage(err), isLoading: false });
      }
    }
  },

  setSearchQuery: (q: string) => {
    set({ searchQuery: q });
  },

  selectVersion: async (id: string | null) => {
    selectVersionSeq += 1;
    const reqSeq = selectVersionSeq;
    const epoch = get().sessionEpoch;
    if (!id) {
      set({ selectedVersionId: null, selectedVersion: null });
      return;
    }
    const prev = get().selectedVersion;
    // 切换到新版本时立即清空旧详情，避免“高亮 A、详情显示 B”
    set({
      selectedVersionId: id,
      selectedVersion: prev?.id === id ? prev : null,
    });
    try {
      const detail = await api.getVersion(id);
      if (reqSeq === selectVersionSeq && epoch === get().sessionEpoch) {
        set({ selectedVersion: detail });
      }
    } catch (err: any) {
      if (reqSeq === selectVersionSeq && epoch === get().sessionEpoch) {
        set({
          selectedVersionId: null,
          selectedVersion: null,
          error: api.extractErrorMessage(err),
        });
      }
    }
  },

  activateVersion: async (id: string) => {
    const epoch = get().sessionEpoch;
    try {
      await api.activateVersion(id);
      if (epoch !== get().sessionEpoch) return;
      await get().loadOverview();
      if (epoch !== get().sessionEpoch) return;
      await get().selectVersion(id);
    } catch (err: any) {
      if (epoch === get().sessionEpoch) {
        set({ error: api.extractErrorMessage(err) });
      }
    }
  },

  toggleLock: async (id: string) => {
    if (get().lockingIds[id]) return;
    const epoch = get().sessionEpoch;
    const nodeVersion = get().overview?.dag?.nodes?.find((n) => n.id === id)?.data?.version;
    const selected = get().selectedVersion;
    const currentlyLocked =
      nodeVersion !== undefined
        ? Boolean(nodeVersion.is_locked)
        : Boolean(selected && selected.id === id && selected.is_locked);

    set((state) => ({ lockingIds: { ...state.lockingIds, [id]: true } }));
    try {
      if (currentlyLocked) {
        await api.unlockVersion(id);
      } else {
        await api.lockVersion(id);
      }
      if (epoch !== get().sessionEpoch) return;
      await get().loadOverview();
      if (epoch !== get().sessionEpoch) return;
      if (get().selectedVersionId === id) {
        await get().selectVersion(id);
      }
    } catch (err: any) {
      if (epoch === get().sessionEpoch) {
        set({ error: api.extractErrorMessage(err) });
      }
    } finally {
      if (epoch === get().sessionEpoch) {
        set((state) => {
          const next = { ...state.lockingIds };
          delete next[id];
          return { lockingIds: next };
        });
      }
    }
  },

  openDiff: async (base: string, target: string, path?: string) => {
    diffRequestSeq += 1;
    const reqSeq = diffRequestSeq;
    const epoch = get().sessionEpoch;
    set({
      isDiffOpen: true,
      diffBaseId: base,
      diffTargetId: target,
      isDiffLoading: true,
      diffData: null,
      selectedDiffFile: path || null,
    });
    try {
      const data = await api.getDiff(base, target, path);
      if (reqSeq !== diffRequestSeq || epoch !== get().sessionEpoch || !get().isDiffOpen) return;
      const hasRequestedFile = Boolean(path && data.changed_files.some((f) => f.path === path));
      const firstChanged = data.changed_files.find((f) => f.status !== 'unchanged')?.path ?? null;
      const defaultFile = hasRequestedFile ? path! : firstChanged;
      let finalData = data;
      // 未指定 path 或切换版本后旧 path 不在新变更列表时，补拉首个变更文件详情避免空态/失效展示
      if (!hasRequestedFile && defaultFile) {
        const detail = await api.getDiff(base, target, defaultFile);
        if (reqSeq !== diffRequestSeq || epoch !== get().sessionEpoch || !get().isDiffOpen) return;
        finalData = detail;
      } else if (!hasRequestedFile && !defaultFile) {
        finalData = { ...data, file_diff: undefined };
      }
      set({
        diffData: finalData,
        selectedDiffFile: defaultFile,
        isDiffLoading: false,
      });
    } catch (err: any) {
      if (reqSeq !== diffRequestSeq || epoch !== get().sessionEpoch) return;
      set({ error: api.extractErrorMessage(err), isDiffLoading: false });
    }
  },

  closeDiff: () => {
    diffRequestSeq += 1;
    set({ isDiffOpen: false, diffData: null, selectedDiffFile: null, isDiffLoading: false });
  },

  setDiffMode: (mode: DiffMode) => {
    set({ diffMode: mode });
  },

  selectDiffFile: async (path: string) => {
    const { diffBaseId, diffTargetId, sessionEpoch: epoch } = get();
    if (!diffBaseId || !diffTargetId) return;

    diffRequestSeq += 1;
    const reqSeq = diffRequestSeq;
    set({ selectedDiffFile: path, isDiffLoading: true });
    try {
      const data = await api.getDiff(diffBaseId, diffTargetId, path);
      if (reqSeq !== diffRequestSeq || epoch !== get().sessionEpoch || !get().isDiffOpen) return;
      set({ diffData: data, isDiffLoading: false });
    } catch (err: any) {
      if (reqSeq !== diffRequestSeq || epoch !== get().sessionEpoch) return;
      // 失败时清空旧文件的 file_diff，避免在新选中的文件名下串显示上一文件内容
      set((state) => ({
        error: api.extractErrorMessage(err),
        isDiffLoading: false,
        diffData: state.diffData ? { ...state.diffData, file_diff: undefined } : null,
      }));
    }
  },

  setEvolveModalOpen: (open: boolean) => set({ isEvolveModalOpen: open }),
  setTrashModalOpen: (open: boolean) => set({ isTrashModalOpen: open }),
  setSettingsModalOpen: (open: boolean) => set({ isSettingsModalOpen: open }),

  openDeleteModal: (id: string) => {
    set({ isDeleteModalOpen: true, versionToDelete: id, deleteError: null });
  },

  closeDeleteModal: () => {
    if (get().isDeleting) return;
    set({ isDeleteModalOpen: false, versionToDelete: null, deleteError: null });
  },

  confirmDelete: async () => {
    const { versionToDelete: id, isDeleting, sessionEpoch: epoch } = get();
    if (!id || isDeleting) return;

    set({ deleteError: null, isDeleting: true });
    try {
      await api.deleteVersion(id);
      if (epoch !== get().sessionEpoch) return;
      set({ isDeleteModalOpen: false, versionToDelete: null, deleteError: null, isDeleting: false });
      await get().loadOverview();
      if (epoch !== get().sessionEpoch) return;
      if (get().selectedVersionId === id) {
        set({ selectedVersionId: null, selectedVersion: null });
      }
    } catch (err: any) {
      if (epoch !== get().sessionEpoch) return;
      const msg = api.extractErrorMessage(err);
      set({ error: msg, deleteError: msg, isDeleting: false });
    }
  },
}));
