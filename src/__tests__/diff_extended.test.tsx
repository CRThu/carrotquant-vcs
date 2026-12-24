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
  it('ImageDiffView shows unsupported notice for non-image non-html file path', () => {
    render(<ImageDiffView baseVersion="v1" targetVersion="v2" filePath="src/strategy.py" />);
    expect(screen.getByText('不支持的产物格式')).toBeInTheDocument();
    expect(screen.getByText(/仅支持 PNG、JPG、SVG、WebP 等图片及 HTML 产物/)).toBeInTheDocument();
  });

  it('ImageDiffView renders sandboxed iframes without URL token for HTML artifacts', () => {
    render(<ImageDiffView baseVersion="v1" targetVersion="v2" filePath="out/summary.html" />);
    const baseFrame = screen.getByTitle('基准 HTML Artifact');
    const targetFrame = screen.getByTitle('目标 HTML Artifact');
    expect(baseFrame.tagName).toBe('IFRAME');
    expect(targetFrame.tagName).toBe('IFRAME');
    expect(baseFrame).toHaveAttribute('sandbox', 'allow-scripts');
    expect(targetFrame).toHaveAttribute('sandbox', 'allow-scripts');
    expect(baseFrame).toHaveAttribute('referrerpolicy', 'no-referrer');
    expect(baseFrame).toHaveAttribute('src', '/api/v1/versions/v1/files/raw?path=out%2Fsummary.html');
    expect(targetFrame).toHaveAttribute('src', '/api/v1/versions/v2/files/raw?path=out%2Fsummary.html');
    expect(baseFrame.getAttribute('src')).not.toContain('token=');
    expect(targetFrame.getAttribute('src')).not.toContain('token=');
  });

  it('ImageDiffView shows placeholder instead of 404 iframe when HTML file is added', async () => {
    const { useWorkspaceStore } = await import('../store/workspaceStore');
    useWorkspaceStore.setState({
      diffData: {
        base_version: 'v1',
        target_version: 'v2',
        changed_files: [
          { path: 'out/new.html', status: 'added', is_binary: false, base_size: 0, target_size: 128 },
        ],
      },
    });
    render(<ImageDiffView baseVersion="v1" targetVersion="v2" filePath="out/new.html" />);
    expect(screen.getByText('基准版本无此文件')).toBeInTheDocument();
    expect(screen.queryByTitle('基准 HTML Artifact')).not.toBeInTheDocument();
    expect(screen.getByTitle('目标 HTML Artifact')).toBeInTheDocument();
    useWorkspaceStore.setState({ diffData: null });
  });

  it('ImageDiffView renders base and target image elements with error placeholder on load failure', () => {
    render(<ImageDiffView baseVersion="v1" targetVersion="v2" filePath="artifacts/equity.png" />);
    expect(screen.getByText('基准: v1')).toBeInTheDocument();
    expect(screen.getByText('目标: v2')).toBeInTheDocument();

    const imgs = screen.getAllByRole('img');
    expect(imgs.length).toBe(2);
    expect(imgs[0]).toHaveAttribute('src', expect.stringContaining('/versions/v1/files/raw?path=artifacts%2Fequity.png'));
    expect(imgs[1]).toHaveAttribute('src', expect.stringContaining('/versions/v2/files/raw?path=artifacts%2Fequity.png'));

    // Trigger onError handler -> shows explicit error placeholder
    fireEvent.error(imgs[0]);
    expect(screen.getByText('基准图片加载失败')).toBeInTheDocument();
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
