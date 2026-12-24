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

  const isBaseMissing = fileStatus === 'added';
  const isTargetMissing = fileStatus === 'deleted';
  const isImageFile = /\.(png|jpe?g|gif|webp|bmp|svg)$/i.test(filePath);
  const isHtmlFile = /\.(html?)$/i.test(filePath);

  useEffect(() => {
    setBaseImgError(false);
    setTargetImgError(false);
  }, [baseVersion, targetVersion, filePath]);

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

  const baseRawUrl = api.getRawFileUrl(baseVersion, filePath);
  const targetRawUrl = api.getRawFileUrl(targetVersion, filePath);

  const renderPanelBody = (
    label: string,
    missing: boolean,
    rawUrl: string,
    imgError: boolean,
    onImgError: () => void
  ) => {
    if (missing) {
      return (
        <div className="flex-1 min-h-[240px] flex items-center justify-center text-xs text-slate-500 font-mono">
          {label}版本无此文件
        </div>
      );
    }
    if (isHtmlFile) {
      // 认证走 HttpOnly Cookie（URL 无 Token），配合后端 sandbox allow-scripts 与严格 CSP 隔离宿主
      return (
        <div className="flex-1 min-h-[560px] bg-[#0b0f19] overflow-hidden">
          <iframe
            src={rawUrl}
            title={`${label} HTML Artifact`}
            sandbox="allow-scripts"
            referrerPolicy="no-referrer"
            className="w-full h-full min-h-[560px] border-0 bg-white"
          />
        </div>
      );
    }
    if (imgError) {
      return (
        <div className="flex-1 min-h-[240px] flex flex-col items-center justify-center text-xs text-rose-400 space-y-1.5">
          <AlertTriangle className="w-5 h-5" />
          <span>{label}图片加载失败</span>
        </div>
      );
    }
    return (
      <div className="flex-1 flex items-center justify-center p-4 bg-dot-grid overflow-hidden">
        <img
          src={rawUrl}
          alt={`${label} Artifact`}
          className="max-h-[500px] max-w-full object-contain rounded shadow"
          onError={onImgError}
        />
      </div>
    );
  };

  return (
    <div className="flex-1 h-full w-full overflow-y-auto bg-[#0b0f19] p-6 select-none">
      <div className="grid grid-cols-2 gap-6 h-full">
        <div className="flex flex-col bg-[#111827] border border-[#1e293b] rounded-lg overflow-hidden">
          <div className="bg-[#182234] px-4 py-2 border-b border-[#1e293b] flex items-center justify-between">
            <span className="font-mono text-xs font-semibold text-slate-300">
              基准: {baseVersion}
            </span>
            <span className="text-[10px] text-slate-500 font-mono">{filePath}</span>
          </div>
          {renderPanelBody('基准', isBaseMissing, baseRawUrl, baseImgError, () => setBaseImgError(true))}
        </div>

        <div className="flex flex-col bg-[#111827] border border-[#1e293b] rounded-lg overflow-hidden">
          <div className="bg-[#182234] px-4 py-2 border-b border-[#1e293b] flex items-center justify-between">
            <span className="font-mono text-xs font-semibold text-emerald-400">
              目标: {targetVersion}
            </span>
            <span className="text-[10px] text-slate-500 font-mono">{filePath}</span>
          </div>
          {renderPanelBody('目标', isTargetMissing, targetRawUrl, targetImgError, () => setTargetImgError(true))}
        </div>
      </div>
    </div>
  );
};
