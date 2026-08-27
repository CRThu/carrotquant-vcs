import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/react';
import { Header } from '../components/Header';
import { useWorkspaceStore } from '../store/workspaceStore';

describe('UI: Header Component (All Buttons & Search)', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('renders unactive workspace state with settings button only', () => {
    useWorkspaceStore.setState({
      overview: {
        active: false,
        workspace_path: null,
        workspace: null,
        dag: null,
        recent_workspaces: [],
      },
    });

    render(<Header />);
    expect(screen.getByText('CarrotQuant VCS')).toBeInTheDocument();
    expect(screen.getByTitle('设置')).toBeInTheDocument();
    expect(screen.queryByText('新建版本')).not.toBeInTheDocument();
  });

  it('renders active workspace with all 7 interactive controls and handles clicks', () => {
    const setEvolveModalOpenSpy = vi.fn();
    const setMergeModalOpenSpy = vi.fn();
    const setTrashModalOpenSpy = vi.fn();
    const setSettingsModalOpenSpy = vi.fn();
    const reindexSpy = vi.fn();
    const setSearchQuerySpy = vi.fn();

    useWorkspaceStore.setState({
      overview: {
        active: true,
        workspace_path: 'D:/Quant_Strategies',
        workspace: {
          workspace_name: 'CTA_Portfolio',
          active_version: 'v1_base',
          active_branch: 'main',
          next_version_id: 2,
          branches: { main: 'v1_base' },
          tags: {},
          versions: {
            v1_base: {
              parents: [],
              branch: 'main',
              title: 'Base Strategy',
              created_at: '2026-08-27',
              summary: 'Summary',
            },
          },
        },
        dag: { nodes: [], edges: [] },
        recent_workspaces: [],
      },
      searchQuery: '',
      setSearchQuery: setSearchQuerySpy,
      setEvolveModalOpen: setEvolveModalOpenSpy,
      setMergeModalOpen: setMergeModalOpenSpy,
      setTrashModalOpen: setTrashModalOpenSpy,
      setSettingsModalOpen: setSettingsModalOpenSpy,
      reindex: reindexSpy,
    });

    render(<Header />);

    // 1. Workspace badge button
    const wsBtn = screen.getByTitle('工作区设置');
    expect(wsBtn).toHaveTextContent('CTA_Portfolio');
    fireEvent.click(wsBtn);
    expect(setSettingsModalOpenSpy).toHaveBeenCalledWith(true);

    // 2. Active branch badge
    expect(screen.getByText('main')).toBeInTheDocument();

    // 3. Search input
    const searchInput = screen.getByPlaceholderText('搜索版本、分支或标题...');
    fireEvent.change(searchInput, { target: { value: 'rsi' } });
    expect(setSearchQuerySpy).toHaveBeenCalledWith('rsi');

    // 4. "新建版本" button
    const newVersionBtn = screen.getByRole('button', { name: /新建版本/i });
    fireEvent.click(newVersionBtn);
    expect(setEvolveModalOpenSpy).toHaveBeenCalledWith(true);

    // 5. "合并分支" button
    const mergeBtn = screen.getByRole('button', { name: /合并分支/i });
    fireEvent.click(mergeBtn);
    expect(setMergeModalOpenSpy).toHaveBeenCalledWith(true);

    // 6. "重新扫描索引" reindex button
    const reindexBtn = screen.getByTitle('重新扫描索引');
    fireEvent.click(reindexBtn);
    expect(reindexSpy).toHaveBeenCalled();

    // 7. "回收站" button
    const trashBtn = screen.getByTitle('回收站');
    fireEvent.click(trashBtn);
    expect(setTrashModalOpenSpy).toHaveBeenCalledWith(true);

    // 8. "设置" button
    const settingsBtn = screen.getByTitle('设置');
    fireEvent.click(settingsBtn);
    expect(setSettingsModalOpenSpy).toHaveBeenCalledWith(true);
  });
});
