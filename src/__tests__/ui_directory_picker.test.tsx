import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { DirectoryPickerModal } from '../features/modals/DirectoryPickerModal';
import * as api from '../api/client';

vi.mock('../api/client', () => ({
  browseDirectories: vi.fn(),
  extractErrorMessage: vi.fn((err: any) => err?.message || 'Error'),
}));

describe('UI: DirectoryPickerModal Component', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('renders drives, navigation controls, and folder entries', async () => {
    (api.browseDirectories as any).mockResolvedValue({
      current_path: 'D:/Projects/Quant',
      parent_path: 'D:/Projects',
      drives: ['C:', 'D:'],
      entries: [
        { name: 'alpha_models', path: 'D:/Projects/Quant/alpha_models', is_dir: true },
        { name: 'beta_hedging', path: 'D:/Projects/Quant/beta_hedging', is_dir: true },
      ],
    });

    render(
      <DirectoryPickerModal
        isOpen={true}
        initialPath="D:/Projects/Quant"
        onClose={vi.fn()}
        onSelect={vi.fn()}
      />
    );

    await waitFor(() => {
      expect(screen.getByText('选择目录')).toBeInTheDocument();
    });

    expect(screen.getByText('C:')).toBeInTheDocument();
    expect(screen.getAllByText('D:').length).toBeGreaterThanOrEqual(1);
    expect(screen.getByText('alpha_models')).toBeInTheDocument();
    expect(screen.getByText('beta_hedging')).toBeInTheDocument();
  });

  it('navigates up when clicking up button', async () => {
    (api.browseDirectories as any)
      .mockResolvedValueOnce({
        current_path: 'D:/Projects/Quant',
        parent_path: 'D:/Projects',
        drives: ['C:', 'D:'],
        entries: [],
      })
      .mockResolvedValueOnce({
        current_path: 'D:/Projects',
        parent_path: 'D:/',
        drives: ['C:', 'D:'],
        entries: [{ name: 'Quant', path: 'D:/Projects/Quant', is_dir: true }],
      });

    render(
      <DirectoryPickerModal
        isOpen={true}
        initialPath="D:/Projects/Quant"
        onClose={vi.fn()}
        onSelect={vi.fn()}
      />
    );

    await waitFor(() => {
      expect(screen.getByTitle('上一级目录')).not.toBeDisabled();
    });

    const upBtn = screen.getByTitle('上一级目录');
    fireEvent.click(upBtn);

    await waitFor(() => {
      expect(api.browseDirectories).toHaveBeenCalledWith('D:/Projects');
    });
  });

  it('double clicking folder enters subdirectory', async () => {
    (api.browseDirectories as any)
      .mockResolvedValueOnce({
        current_path: 'D:/Projects',
        parent_path: 'D:/',
        drives: ['C:', 'D:'],
        entries: [{ name: 'Quant', path: 'D:/Projects/Quant', is_dir: true }],
      })
      .mockResolvedValueOnce({
        current_path: 'D:/Projects/Quant',
        parent_path: 'D:/Projects',
        drives: ['C:', 'D:'],
        entries: [{ name: 'v1_cta', path: 'D:/Projects/Quant/v1_cta', is_dir: true }],
      });

    render(
      <DirectoryPickerModal
        isOpen={true}
        initialPath="D:/Projects"
        onClose={vi.fn()}
        onSelect={vi.fn()}
      />
    );

    await waitFor(() => {
      expect(screen.getByText('Quant')).toBeInTheDocument();
    });

    const folderEntry = screen.getByText('Quant');
    fireEvent.doubleClick(folderEntry);

    await waitFor(() => {
      expect(api.browseDirectories).toHaveBeenCalledWith('D:/Projects/Quant');
    });
  });

  it('calls onSelect and onClose when confirming selection', async () => {
    (api.browseDirectories as any).mockResolvedValue({
      current_path: 'D:/Projects',
      parent_path: 'D:/',
      drives: ['C:', 'D:'],
      entries: [{ name: 'SelectedDir', path: 'D:/Projects/SelectedDir', is_dir: true }],
    });

    const onSelectSpy = vi.fn();
    const onCloseSpy = vi.fn();

    render(
      <DirectoryPickerModal
        isOpen={true}
        initialPath="D:/Projects"
        onClose={onCloseSpy}
        onSelect={onSelectSpy}
      />
    );

    await waitFor(() => {
      expect(screen.getByText('SelectedDir')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByText('SelectedDir'));
    fireEvent.click(screen.getByRole('button', { name: /确认选择/i }));

    expect(onSelectSpy).toHaveBeenCalledWith('D:/Projects/SelectedDir');
    expect(onCloseSpy).toHaveBeenCalled();
  });
});
