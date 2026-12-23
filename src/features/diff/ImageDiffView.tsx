import React, { useState, useEffect } from 'react';
import { Image as ImageIcon, AlertTriangle } from 'lucide-react';
import * as api from '../../api/client';
import { useWorkspaceStore } from '../../store/workspaceStore';

interface ImageDiffViewProps {
  baseVersion: string;
  targetVersion: string;
  filePath: string;
}

export const ImageDiffView: React.FC<ImageDiffViewProps> = ({
  baseVersion,
  targetVersion,
  filePath,
}) => {
  const fileStatus = useWorkspaceStore(
    (s) => s.diffData?.changed_files.find((f) => f.path === filePath)?.status
  );
  const [baseImgError, setBaseImgError] = useState(false);
  const [targetImgError, setTargetImgError] = useState(false);

  useEffect(() => {
    setBaseImgError(false);
    setTargetImgError(false);
  }, [baseVersion, targetVersion, filePath]);

  const baseImgUrl = api.getRawFileUrl(baseVersion, filePath);
  const targetImgUrl = api.getRawFileUrl(targetVersion, filePath);
  const isBaseMissing = fileStatus === 'added';
  const isTargetMissing = fileStatus === 'deleted';

  const isImageFile = /\.(png|jpe?g|gif|webp|bmp|svg)$/i.test(filePath);
  const isHtmlFile = /\.(html?)$/i.test(filePath);

  if (!isImageFile && !isHtmlFile) {
    return (
      <div className="flex-1 h-full flex flex-col items-center justify-center p-8 text-center text-slate-400 select-none">
        <div className="bg-[#111827] border border-[#1e293b] rounded-xl p-8 max-w-md space-y-2">
          <ImageIcon className="w-8 h-8 text-slate-500 mx-auto" />
          <p className="font-semibold text-slate-200">不支持的产物格式</p>
          <p className="text-xs">
            仅支持 PNG、JPG、SVG、WebP 等图片及 HTML 产物。
          </p>
        </div>
      </div>
    );
  }

  return (
    <div className="flex-1 h-full w-full overflow-y-auto bg-[#0b0f19] p-6 select-none">
      <div className="grid grid-cols-2 gap-6 h-full">
        {/* 基准版本产物 */}
        <div className="flex flex-col bg-[#111827] border border-[#1e293b] rounded-lg overflow-hidden">
          <div className="bg-[#182234] px-4 py-2 border-b border-[#1e293b] flex items-center justify-between">
            <span className="font-mono text-xs font-semibold text-slate-300">
              基准: {baseVersion}
            </span>
            <span className="text-[10px] text-slate-500 font-mono">{filePath}</span>
          </div>
          {isBaseMissing ? (
            <div className="flex-1 min-h-[240px] flex items-center justify-center text-xs text-slate-500 font-mono">
              基准版本无此文件
            </div>
          ) : isHtmlFile ? (
            // 仅授予 allow-scripts（不含 allow-same-origin），配合后端 CSP connect-src 'none' 隔离宿主 API 与存储
            <div className="flex-1 min-h-[560px] bg-[#0b0f19] overflow-hidden">
              <iframe
                src={baseImgUrl}
                title="Base HTML Artifact"
                sandbox="allow-scripts"
                className="w-full h-full min-h-[560px] border-0 bg-white"
              />
            </div>
          ) : baseImgError ? (
            <div className="flex-1 min-h-[240px] flex flex-col items-center justify-center text-xs text-rose-400 space-y-1.5">
              <AlertTriangle className="w-5 h-5" />
              <span>基准图片加载失败</span>
            </div>
          ) : (
            <div className="flex-1 flex items-center justify-center p-4 bg-dot-grid overflow-hidden">
              <img
                src={baseImgUrl}
                alt="Base Artifact"
                className="max-h-[500px] max-w-full object-contain rounded shadow"
                onError={() => setBaseImgError(true)}
              />
            </div>
          )}
        </div>

        {/* 目标版本产物 */}
        <div className="flex flex-col bg-[#111827] border border-[#1e293b] rounded-lg overflow-hidden">
          <div className="bg-[#182234] px-4 py-2 border-b border-[#1e293b] flex items-center justify-between">
            <span className="font-mono text-xs font-semibold text-emerald-400">
              目标: {targetVersion}
            </span>
            <span className="text-[10px] text-slate-500 font-mono">{filePath}</span>
          </div>
          {isTargetMissing ? (
            <div className="flex-1 min-h-[240px] flex items-center justify-center text-xs text-slate-500 font-mono">
              目标版本无此文件
            </div>
          ) : isHtmlFile ? (
            <div className="flex-1 min-h-[560px] bg-[#0b0f19] overflow-hidden">
              <iframe
                src={targetImgUrl}
                title="Target HTML Artifact"
                sandbox="allow-scripts"
                className="w-full h-full min-h-[560px] border-0 bg-white"
              />
            </div>
          ) : targetImgError ? (
            <div className="flex-1 min-h-[240px] flex flex-col items-center justify-center text-xs text-rose-400 space-y-1.5">
              <AlertTriangle className="w-5 h-5" />
              <span>目标图片加载失败</span>
            </div>
          ) : (
            <div className="flex-1 flex items-center justify-center p-4 bg-dot-grid overflow-hidden">
              <img
                src={targetImgUrl}
                alt="Target Artifact"
                className="max-h-[500px] max-w-full object-contain rounded shadow"
                onError={() => setTargetImgError(true)}
              />
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
