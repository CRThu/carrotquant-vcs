import { describe, it, expect, vi } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/react';
import { ImageDiffView } from '../features/diff/ImageDiffView';
import { SourceDiffView } from '../features/diff/SourceDiffView';

vi.mock('@monaco-editor/react', () => ({
  DiffEditor: (props: any) => (
    <div data-testid="mock-diff-editor">
      <div data-testid="original">{props.original}</div>
      <div data-testid="modified">{props.modified}</div>
      <div data-testid="lang">{props.language}</div>
    </div>
  ),
}));

describe('Diff Extended Coverage: ImageDiffView & SourceDiffView', () => {
  it('ImageDiffView shows non-image notice for non-image file path', () => {
    render(<ImageDiffView baseVersion="v1" targetVersion="v2" filePath="src/strategy.py" />);
    expect(screen.getByText('非图片格式')).toBeInTheDocument();
    expect(screen.getByText(/仅支持 PNG、JPG、SVG/)).toBeInTheDocument();
  });

  it('ImageDiffView renders base and target image elements with onError hiding', () => {
    render(<ImageDiffView baseVersion="v1" targetVersion="v2" filePath="artifacts/equity.png" />);
    expect(screen.getByText('基准: v1')).toBeInTheDocument();
    expect(screen.getByText('目标: v2')).toBeInTheDocument();

    const imgs = screen.getAllByRole('img');
    expect(imgs.length).toBe(2);
    expect(imgs[0]).toHaveAttribute('src', expect.stringContaining('/versions/v1/files/raw?path=artifacts%2Fequity.png'));
    expect(imgs[1]).toHaveAttribute('src', expect.stringContaining('/versions/v2/files/raw?path=artifacts%2Fequity.png'));

    // Trigger onError handler
    fireEvent.error(imgs[0]);
    expect(imgs[0].style.display).toBe('none');
  });

  it('SourceDiffView shows binary notice when isBinary is true', () => {
    render(<SourceDiffView baseContent="" targetContent="" language="plaintext" isBinary={true} />);
    expect(screen.getByText('二进制文件')).toBeInTheDocument();
    expect(screen.getByText(/不支持文本源码比对/)).toBeInTheDocument();
  });

  it('SourceDiffView renders Monaco DiffEditor with code and language', () => {
    render(
      <SourceDiffView
        baseContent="def original(): pass"
        targetContent="def modified(): pass"
        language="python"
        isBinary={false}
      />
    );
    expect(screen.getByTestId('mock-diff-editor')).toBeInTheDocument();
    expect(screen.getByTestId('original')).toHaveTextContent('def original(): pass');
    expect(screen.getByTestId('modified')).toHaveTextContent('def modified(): pass');
    expect(screen.getByTestId('lang')).toHaveTextContent('python');
  });
});
