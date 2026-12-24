import React, { useEffect, useRef } from 'react';
import { DiffEditor, type DiffOnMount } from '@monaco-editor/react';

interface SourceDiffViewProps {
  baseContent: string;
  targetContent: string;
  language: string;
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
    <div className="flex-1 h-full w-full overflow-hidden bg-[#1e1e1e]">
      <DiffEditor
        original={baseContent}
        modified={targetContent}
        language={language}
        theme="vs-dark"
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
          fontFamily: "'JetBrains Mono', 'Fira Code', Cascadia Code, monospace",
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
  isBinary,
}) => {
  if (isBinary) {
    return (
      <div className="flex-1 h-full flex flex-col items-center justify-center p-8 text-center text-slate-400 select-none">
        <div className="bg-[#111827] border border-[#1e293b] rounded-xl p-8 max-w-md space-y-2">
          <p className="font-semibold text-slate-200">二进制文件</p>
          <p className="text-xs">
            不支持文本源码比对，请切换至「产物图表对比」。
          </p>
        </div>
      </div>
    );
  }

  return (
    <MonacoDiffPanel
      baseContent={baseContent}
      targetContent={targetContent}
      language={language}
    />
  );
};
