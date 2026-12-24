import React, { useEffect, useRef } from 'react';
import { DiffEditor, type DiffOnMount } from '@monaco-editor/react';
import { useTheme } from '../../utils/theme';
import { resolveMonacoLanguage } from '../../utils/monacoSetup';

interface SourceDiffViewProps {
  baseContent: string;
  targetContent: string;
  language: string;
  filename?: string;
  isBinary?: boolean;
}

/**
 * 独立子组件持有 editorRef 与卸载清理：确保 isBinary false -> true 切换时立即执行
 * setModel(null) -> dispose()，避免 TextModel 泄漏及后续对已销毁实例的误调用
 */
const MonacoDiffPanel: React.FC<Omit<SourceDiffViewProps, 'isBinary'>> = ({
  baseContent,
  targetContent,
  language,
}) => {
  const { resolvedTheme } = useTheme();
  const editorRef = useRef<Parameters<DiffOnMount>[0] | null>(null);

  useEffect(() => {
    return () => {
      const editor = editorRef.current;
      if (!editor) return;
      editorRef.current = null;
      const model = editor.getModel();
      editor.setModel(null);
      model?.original?.dispose();
      model?.modified?.dispose();
    };
  }, []);

  return (
    <div className="flex-1 h-full w-full overflow-hidden bg-surface">
      <DiffEditor
        original={baseContent}
        modified={targetContent}
        language={language}
        theme={resolvedTheme === 'dark' ? 'vs-dark' : 'vs'}
        keepCurrentOriginalModel
        keepCurrentModifiedModel
        onMount={(editor) => {
          editorRef.current = editor;
        }}
        options={{
          readOnly: true,
          renderSideBySide: true,
          minimap: { enabled: true },
          scrollBeyondLastLine: false,
          fontSize: 12,
          fontFamily: "'Cascadia Code', 'Fira Code', Consolas, monospace",
          lineNumbers: 'on',
          automaticLayout: true,
          originalEditable: false,
        }}
      />
    </div>
  );
};

export const SourceDiffView: React.FC<SourceDiffViewProps> = ({
  baseContent,
  targetContent,
  language,
  filename,
  isBinary,
}) => {
  if (isBinary) {
    return (
      <div className="flex-1 h-full flex flex-col items-center justify-center p-8 text-center text-ink-muted select-none">
        <div className="bg-surface border border-line rounded-xl p-8 max-w-md space-y-2">
          <p className="font-semibold text-ink">二进制文件</p>
          <p className="text-xs">
            不支持文本源码比对，请切换至「产物图表对比」。
          </p>
        </div>
      </div>
    );
  }

  const effectiveLanguage = resolveMonacoLanguage(filename, language);

  return (
    <MonacoDiffPanel
      baseContent={baseContent}
      targetContent={targetContent}
      language={effectiveLanguage}
    />
  );
};
