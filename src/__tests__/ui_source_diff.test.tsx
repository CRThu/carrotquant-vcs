import { describe, it, expect, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { DiffEditor } from '@monaco-editor/react';
import { SourceDiffView } from '../features/diff/SourceDiffView';

vi.mock('@monaco-editor/react', () => ({
  DiffEditor: vi.fn(({ original, modified, language }: any) => (
    <div data-testid="mock-diff-editor" data-lang={language}>
      <pre data-testid="diff-orig">{original}</pre>
      <pre data-testid="diff-mod">{modified}</pre>
    </div>
  )),
}));

describe('UI: SourceDiffView Component', () => {
  it('renders binary warning when isBinary is true', () => {
    render(
      <SourceDiffView
        baseContent=""
        targetContent=""
        language="python"
        isBinary={true}
      />
    );

    expect(screen.getByText('二进制文件')).toBeInTheDocument();
    expect(
      screen.getByText('不支持文本源码比对，请切换至「产物图表对比」。')
    ).toBeInTheDocument();
  });

  it('renders Monaco DiffEditor with original and modified content when isBinary is false', () => {
    render(
      <SourceDiffView
        baseContent="def original_strategy():\n    pass"
        targetContent="def evolved_strategy():\n    return 42"
        language="python"
        isBinary={false}
      />
    );

    expect(screen.getByTestId('mock-diff-editor')).toBeInTheDocument();
    expect(screen.getByTestId('diff-orig')).toHaveTextContent('original_strategy');
    expect(screen.getByTestId('diff-mod')).toHaveTextContent('evolved_strategy');
  });

  it('detaches and disposes models immediately when isBinary switches false -> true', () => {
    const order: string[] = [];
    const fakeEditor = {
      getModel: vi.fn(() => ({
        original: { dispose: vi.fn(() => order.push('orig.dispose')) },
        modified: { dispose: vi.fn(() => order.push('mod.dispose')) },
      })),
      setModel: vi.fn(() => order.push('setModel(null)')),
    };

    vi.mocked(DiffEditor).mockImplementationOnce(({ onMount }: any) => {
      onMount?.(fakeEditor, {});
      return <div data-testid="mock-diff-editor" />;
    });

    const { rerender, unmount } = render(
      <SourceDiffView baseContent="a" targetContent="b" language="python" isBinary={false} />
    );

    rerender(<SourceDiffView baseContent="" targetContent="" language="python" isBinary={true} />);
    expect(screen.getByText('二进制文件')).toBeInTheDocument();
    expect(order).toEqual(['setModel(null)', 'orig.dispose', 'mod.dispose']);

    unmount();
    expect(fakeEditor.getModel).toHaveBeenCalledTimes(1);
    expect(fakeEditor.setModel).toHaveBeenCalledTimes(1);
  });
});
