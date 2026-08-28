import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { EmptyState } from '../components/EmptyState';
import { useWorkspaceStore } from '../store/workspaceStore';
import * as api from '../api/client';

vi.mock('../api/client', () => ({
  browseDirectories: vi.fn(),
  openWorkspace: vi.fn(),
  extractErrorMessage: vi.fn((err: any) => err?.message || 'Error'),
}));

describe('UI: EmptyState & Directory Picker Integration', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useWorkspaceStore.setState({
      overview: {
        active: false,
        workspace_path: null,
        workspace: null,
        dag: null,
        recent_workspaces: ['D:/Quant_Strategies', 'E:/Alpha_Lab'],
      },
    });
  });

  it('renders title, input, browse button and recent workspaces correctly', () => {
    render(<EmptyState />);
    expect(screen.getByText('打开工作区')).toBeInTheDocument();
    expect(screen.getByPlaceholderText(/工作区/i)).toBeInTheDocument();
    expect(screen.getByTitle('选择目录')).toBeInTheDocument();
    expect(screen.getByText('D:/Quant_Strategies')).toBeInTheDocument();
    expect(screen.getByText('E:/Alpha_Lab')).toBeInTheDocument();
  });

  it('renders "暂无历史工作区" when recent_workspaces is empty', () => {
    useWorkspaceStore.setState({
      overview: {
        active: false,
        workspace_path: null,
        workspace: null,
        dag: null,
        recent_workspaces: [],
      },
    });
    render(<EmptyState />);
    expect(screen.getByText('暂无历史工作区')).toBeInTheDocument();
  });

  it('clicking recent workspace triggers openWorkspace', async () => {
    const openWorkspaceSpy = vi.fn().mockResolvedValue({});
    useWorkspaceStore.setState({ openWorkspace: openWorkspaceSpy });

    render(<EmptyState />);
    const recentBtn = screen.getByText('D:/Quant_Strategies');
    fireEvent.click(recentBtn);

    expect(openWorkspaceSpy).toHaveBeenCalledWith('D:/Quant_Strategies');
  });

  it('typing path and clicking open button triggers openWorkspace', async () => {
    const openWorkspaceSpy = vi.fn().mockResolvedValue({});
    useWorkspaceStore.setState({ openWorkspace: openWorkspaceSpy });

    render(<EmptyState />);
    const input = screen.getByPlaceholderText(/工作区/i);
    fireEvent.change(input, { target: { value: 'C:/MyWorkspace' } });

    const openBtn = screen.getByRole('button', { name: /打开/i });
    fireEvent.click(openBtn);

    expect(openWorkspaceSpy).toHaveBeenCalledWith('C:/MyWorkspace');
  });

  it('clicking "..." button opens custom DirectoryPickerModal and selecting updates input', async () => {
    (api.browseDirectories as any).mockResolvedValue({
      current_path: 'D:/Projects',
      parent_path: 'D:/',
      drives: ['C:', 'D:'],
      entries: [
        { name: 'MyStrategyHub', path: 'D:/Projects/MyStrategyHub', is_dir: true },
      ],
    });

    render(<EmptyState />);
    const browseBtn = screen.getByTitle('选择目录');
    fireEvent.click(browseBtn);

    // Modal should appear
    await waitFor(() => {
      expect(screen.getByText('选择目录')).toBeInTheDocument();
    });

    expect(screen.getByText('D:/Projects')).toBeInTheDocument();
    expect(screen.getByText('MyStrategyHub')).toBeInTheDocument();

    // Select the folder
    const entry = screen.getByText('MyStrategyHub');
    fireEvent.click(entry);

    const confirmBtn = screen.getByRole('button', { name: /确认选择/i });
    fireEvent.click(confirmBtn);

    // Modal closes and input receives value
    await waitFor(() => {
      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    });

    const input = screen.getByPlaceholderText(/工作区/i) as HTMLInputElement;
    expect(input.value).toBe('D:/Projects/MyStrategyHub');
  });

  it('clicking remove button triggers removeRecentWorkspace for that item', async () => {
    const removeRecentWorkspaceSpy = vi.fn().mockResolvedValue(undefined);
    useWorkspaceStore.setState({ removeRecentWorkspace: removeRecentWorkspaceSpy });

    render(<EmptyState />);
    const removeBtns = screen.getAllByTitle('从历史记录移除');
    expect(removeBtns.length).toBe(2);

    fireEvent.click(removeBtns[0]);
    expect(removeRecentWorkspaceSpy).toHaveBeenCalledWith('D:/Quant_Strategies');
  });

  it('clicking clean invalid button triggers removeRecentWorkspace with cleanInvalid=true', async () => {
    const removeRecentWorkspaceSpy = vi.fn().mockResolvedValue(undefined);
    useWorkspaceStore.setState({ removeRecentWorkspace: removeRecentWorkspaceSpy });

    render(<EmptyState />);
    const cleanBtn = screen.getByText('清理失效路径');
    fireEvent.click(cleanBtn);

    expect(removeRecentWorkspaceSpy).toHaveBeenCalledWith(undefined, true);
  });
});
