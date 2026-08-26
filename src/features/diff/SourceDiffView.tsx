import React from 'react';
import { DiffEditor } from '@monaco-editor/react';

interface SourceDiffViewProps {
  baseContent: string;
  targetContent: string;
  language: string;
  isBinary?: boolean;
}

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
    <div className="flex-1 h-full w-full overflow-hidden bg-[#1e1e1e]">
      <DiffEditor
        original={baseContent}
        modified={targetContent}
        language={language}
        theme="vs-dark"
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
