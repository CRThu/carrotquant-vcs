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
      <div className="flex-1 h-full flex flex-col items-center justify-center p-8 text-center text-ink-muted select-none">
        <div className="bg-surface border border-line rounded-xl p-8 max-w-md space-y-2">
          <ImageIcon className="w-8 h-8 text-ink-muted mx-auto" />
          <p className="font-semibold text-ink">不支持的产物格式</p>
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
        <div className="flex-1 min-h-[240px] flex items-center justify-center text-xs text-ink-muted font-mono">
          {label}版本无此文件
        </div>
      );
    }
    if (isHtmlFile) {
      // 认证走 HttpOnly Cookie（URL 无 Token），配合后端 sandbox allow-scripts 与严格 CSP 隔离宿主；外框加 1px 清晰边界适配亮/暗主题
      return (
        <div className="flex-1 min-h-[560px] bg-canvas p-2 overflow-hidden">
          <iframe
            src={rawUrl}
            title={`${label} HTML Artifact`}
            sandbox="allow-scripts"
            referrerPolicy="no-referrer"
            className="w-full h-full min-h-[544px] rounded border border-line bg-white"
          />
        </div>
      );
    }
    if (imgError) {
      return (
        <div className="flex-1 min-h-[240px] flex flex-col items-center justify-center text-xs text-danger-fg space-y-1.5">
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
          className="max-h-[500px] max-w-full object-contain rounded border border-line shadow-sm"
          onError={onImgError}
        />
      </div>
    );
  };

  return (
    <div className="flex-1 h-full w-full overflow-y-auto bg-canvas p-5 select-none">
      <div className="grid grid-cols-2 gap-5 h-full">
        <div className="flex flex-col bg-surface border border-line rounded-lg overflow-hidden">
          <div className="bg-subtle px-4 py-2 border-b border-line-muted flex items-center justify-between gap-2">
            <span className="font-mono text-xs font-semibold text-ink-secondary shrink-0">
              基准: {baseVersion}
            </span>
            <span className="text-[10px] text-ink-muted font-mono truncate">{filePath}</span>
          </div>
          {renderPanelBody('基准', isBaseMissing, baseRawUrl, baseImgError, () => setBaseImgError(true))}
        </div>

        <div className="flex flex-col bg-surface border border-line rounded-lg overflow-hidden">
          <div className="bg-subtle px-4 py-2 border-b border-line-muted flex items-center justify-between gap-2">
            <span className="font-mono text-xs font-semibold text-accent shrink-0">
              目标: {targetVersion}
            </span>
            <span className="text-[10px] text-ink-muted font-mono truncate">{filePath}</span>
          </div>
          {renderPanelBody('目标', isTargetMissing, targetRawUrl, targetImgError, () => setTargetImgError(true))}
        </div>
      </div>
    </div>
  );
};
