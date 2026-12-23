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
  // 工作区状态
  overview: WorkspaceOverview | null;
  isLoading: boolean;
  error: string | null;
  searchQuery: string;

  // 选中节点与版本
  selectedVersionId: string | null;
  selectedVersion: VersionDetail | null;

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

  // Actions
  loadOverview: () => Promise<void>;
  openWorkspace: (path: string) => Promise<WorkspaceOverview>;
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

export const useWorkspaceStore = create<WorkspaceState>((set, get) => ({
  overview: null,
  isLoading: false,
  error: null,
  searchQuery: '',

  selectedVersionId: null,
  selectedVersion: null,

  isDiffOpen: false,
  diffBaseId: null,
  diffTargetId: null,
  diffMode: 'source',
  diffData: null,
  selectedDiffFile: null,
  isDiffLoading: false,

  isEvolveModalOpen: false,
  isTrashModalOpen: false,
  isSettingsModalOpen: false,
  isDeleteModalOpen: false,
  versionToDelete: null,
  deleteError: null,

  loadOverview: async () => {
    set({ isLoading: true, error: null });
    try {
      const overview = await api.getWorkspaceOverview();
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
      set({ error: api.extractErrorMessage(err), isLoading: false });
    }
  },

  openWorkspace: async (path: string) => {
    set({ isLoading: true, error: null });
    try {
      resetBranchColorRegistry();
      const overview = await api.openWorkspace(path);
      if (overview.workspace?.branches) {
        registerBranches(Object.keys(overview.workspace.branches));
      }
      set({ overview, isLoading: false, selectedVersionId: null, selectedVersion: null });
      return overview;
    } catch (err: any) {
      const msg = api.extractErrorMessage(err);
      set({ error: msg, isLoading: false });
      throw new Error(msg);
    }
  },

  closeWorkspace: async () => {
    set({ isLoading: true, error: null });
    try {
      resetBranchColorRegistry();
      const overview = await api.closeWorkspace();
      set({
        overview,
        isLoading: false,
        selectedVersionId: null,
        selectedVersion: null,
        isDiffOpen: false,
        isEvolveModalOpen: false,
        isTrashModalOpen: false,
        isSettingsModalOpen: false,
        isDeleteModalOpen: false,
      });
    } catch (err: any) {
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
    set({ isLoading: true, error: null });
    try {
      await api.reindexWorkspace();
      await get().loadOverview();
    } catch (err: any) {
      set({ error: api.extractErrorMessage(err), isLoading: false });
    }
  },

  setSearchQuery: (q: string) => {
    set({ searchQuery: q });
  },

  selectVersion: async (id: string | null) => {
    selectVersionSeq += 1;
    const reqSeq = selectVersionSeq;
    if (!id) {
      set({ selectedVersionId: null, selectedVersion: null });
      return;
    }
    set({ selectedVersionId: id });
    try {
      const detail = await api.getVersion(id);
      if (reqSeq === selectVersionSeq) {
        set({ selectedVersion: detail });
      }
    } catch (err: any) {
      if (reqSeq === selectVersionSeq) {
        set({ error: api.extractErrorMessage(err) });
      }
    }
  },

  activateVersion: async (id: string) => {
    try {
      await api.activateVersion(id);
      await get().loadOverview();
      await get().selectVersion(id);
    } catch (err: any) {
      set({ error: api.extractErrorMessage(err) });
    }
  },

  toggleLock: async (id: string) => {
    const nodeVersion = get().overview?.dag?.nodes?.find((n) => n.id === id)?.data?.version;
    const selected = get().selectedVersion;
    const currentlyLocked =
      nodeVersion !== undefined
        ? Boolean(nodeVersion.is_locked)
        : Boolean(selected && selected.id === id && selected.is_locked);

    try {
      if (currentlyLocked) {
        await api.unlockVersion(id);
      } else {
        await api.lockVersion(id);
      }
      await get().loadOverview();
      if (get().selectedVersionId === id) {
        await get().selectVersion(id);
      }
    } catch (err: any) {
      set({ error: api.extractErrorMessage(err) });
    }
  },

  openDiff: async (base: string, target: string, path?: string) => {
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
      const defaultFile = path || (data.changed_files.length > 0 ? data.changed_files[0].path : null);
      set({
        diffData: data,
        selectedDiffFile: defaultFile,
        isDiffLoading: false,
      });
    } catch (err: any) {
      set({ error: api.extractErrorMessage(err), isDiffLoading: false });
    }
  },

  closeDiff: () => {
    set({ isDiffOpen: false, diffData: null, selectedDiffFile: null });
  },

  setDiffMode: (mode: DiffMode) => {
    set({ diffMode: mode });
  },

  selectDiffFile: async (path: string) => {
    const { diffBaseId, diffTargetId } = get();
    if (!diffBaseId || !diffTargetId) return;

    set({ selectedDiffFile: path, isDiffLoading: true });
    try {
      const data = await api.getDiff(diffBaseId, diffTargetId, path);
      set({ diffData: data, isDiffLoading: false });
    } catch (err: any) {
      set({ error: api.extractErrorMessage(err), isDiffLoading: false });
    }
  },

  setEvolveModalOpen: (open: boolean) => set({ isEvolveModalOpen: open }),
  setTrashModalOpen: (open: boolean) => set({ isTrashModalOpen: open }),
  setSettingsModalOpen: (open: boolean) => set({ isSettingsModalOpen: open }),

  openDeleteModal: (id: string) => {
    set({ isDeleteModalOpen: true, versionToDelete: id, deleteError: null });
  },

  closeDeleteModal: () => {
    set({ isDeleteModalOpen: false, versionToDelete: null, deleteError: null });
  },

  confirmDelete: async () => {
    const id = get().versionToDelete;
    if (!id) return;

    set({ deleteError: null });
    try {
      await api.deleteVersion(id);
      set({ isDeleteModalOpen: false, versionToDelete: null, deleteError: null });
      await get().loadOverview();
      if (get().selectedVersionId === id) {
        set({ selectedVersionId: null, selectedVersion: null });
      }
    } catch (err: any) {
      const msg = api.extractErrorMessage(err);
      set({ error: msg, deleteError: msg });
    }
  },
}));
