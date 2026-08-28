import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/react';
import { Header } from '../components/Header';
import { useWorkspaceStore } from '../store/workspaceStore';

describe('UI: Header Component (Streamlined + Workspace Switcher)', () => {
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
    expect(screen.queryByText('新建')).not.toBeInTheDocument();
  });

  it('renders active workspace with workspace dropdown and actions', () => {
    const setEvolveModalOpenSpy = vi.fn();
    const setTrashModalOpenSpy = vi.fn();
    const setSettingsModalOpenSpy = vi.fn();
    const reindexSpy = vi.fn();
    const setSearchQuerySpy = vi.fn();
    const openWorkspaceSpy = vi.fn();
    const removeRecentWorkspaceSpy = vi.fn();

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
        recent_workspaces: ['D:/Quant_Strategies', 'E:/Alpha_Lab'],
      },
      searchQuery: '',
      setSearchQuery: setSearchQuerySpy,
      setEvolveModalOpen: setEvolveModalOpenSpy,
      setTrashModalOpen: setTrashModalOpenSpy,
      setSettingsModalOpen: setSettingsModalOpenSpy,
      reindex: reindexSpy,
      openWorkspace: openWorkspaceSpy,
      removeRecentWorkspace: removeRecentWorkspaceSpy,
    });

    render(<Header />);

    // 1. Workspace dropdown trigger
    const wsBtn = screen.getByTitle('切换工作区');
    expect(wsBtn).toHaveTextContent('CTA_Portfolio');
    fireEvent.click(wsBtn);

    // 验证下拉浮层展示
    expect(screen.getByText('当前工作区')).toBeInTheDocument();
    expect(screen.getByText('E:/Alpha_Lab')).toBeInTheDocument();

    // 点击切换工作区
    fireEvent.click(screen.getByText('E:/Alpha_Lab'));
    expect(openWorkspaceSpy).toHaveBeenCalledWith('E:/Alpha_Lab');

    // 2. Search input
    const searchInput = screen.getByPlaceholderText('搜索版本、分支或标题...');
    fireEvent.change(searchInput, { target: { value: 'rsi' } });
    expect(setSearchQuerySpy).toHaveBeenCalledWith('rsi');

    // 3. "新建" button
    const newVersionBtn = screen.getByRole('button', { name: /新建/i });
    fireEvent.click(newVersionBtn);
    expect(setEvolveModalOpenSpy).toHaveBeenCalledWith(true);

    // 4. "回收站" button
    const trashBtn = screen.getByTitle('回收站');
    fireEvent.click(trashBtn);
    expect(setTrashModalOpenSpy).toHaveBeenCalledWith(true);

    // 5. "设置" button
    const settingsBtn = screen.getByTitle('设置');
    fireEvent.click(settingsBtn);
    expect(setSettingsModalOpenSpy).toHaveBeenCalledWith(true);
  });

  it('renders search dropdown matches and selects a version on click', () => {
    const selectVersionSpy = vi.fn();
    useWorkspaceStore.setState({
      overview: {
        active: true,
        workspace_path: 'D:/Quant_Strategies',
        workspace: {
          workspace_name: 'CTA_Portfolio',
          active_version: 'v1_base',
          active_branch: 'main',
          next_version_id: 3,
          branches: { main: 'v1_base' },
          tags: {},
          versions: {
            v1_base: {
              parents: [],
              branch: 'main',
              title: 'Base Strategy',
              created_at: '2026-08-27',
              summary: 'Base Summary',
            },
            v2_rsi: {
              parents: ['v1_base'],
              branch: 'feature/rsi',
              title: 'RSI Filter Model',
              created_at: '2026-08-27',
              summary: 'RSI Summary',
            },
          },
        },
        dag: { nodes: [], edges: [] },
        recent_workspaces: [],
      },
      searchQuery: 'rsi',
      selectVersion: selectVersionSpy,
    });

    render(<Header />);
    const searchInput = screen.getByPlaceholderText('搜索版本、分支或标题...');
    fireEvent.focus(searchInput);

    // 验证下拉匹配项出现
    expect(screen.getByText('匹配版本 (1)')).toBeInTheDocument();
    expect(screen.getByText('v2_rsi')).toBeInTheDocument();
    expect(screen.getByText('RSI Filter Model')).toBeInTheDocument();

    // 点击匹配项定位版本
    fireEvent.click(screen.getByText('v2_rsi'));
    expect(selectVersionSpy).toHaveBeenCalledWith('v2_rsi');
  });

  it('clicking close workspace button in dropdown triggers closeWorkspace', () => {
    const closeWorkspaceSpy = vi.fn();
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
          versions: {},
        },
        dag: { nodes: [], edges: [] },
        recent_workspaces: ['D:/Quant_Strategies'],
      },
      closeWorkspace: closeWorkspaceSpy,
    });

    render(<Header />);
    const wsBtn = screen.getByTitle('切换工作区');
    fireEvent.click(wsBtn);

    const closeBtn = screen.getByTitle('关闭当前工作区并返回欢迎页');
    expect(closeBtn).toBeInTheDocument();
    fireEvent.click(closeBtn);

    expect(closeWorkspaceSpy).toHaveBeenCalled();
  });
});
