import React from 'react';
import { Image as ImageIcon } from 'lucide-react';
import * as api from '../../api/client';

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
  const baseImgUrl = api.getRawFileUrl(baseVersion, filePath);
  const targetImgUrl = api.getRawFileUrl(targetVersion, filePath);

  const isImageFile = /\.(png|jpe?g|gif|webp|bmp|svg)$/i.test(filePath);

  if (!isImageFile) {
    return (
      <div className="flex-1 h-full flex flex-col items-center justify-center p-8 text-center text-slate-400 select-none">
        <div className="bg-[#111827] border border-[#1e293b] rounded-xl p-8 max-w-md space-y-2">
          <ImageIcon className="w-8 h-8 text-slate-500 mx-auto" />
          <p className="font-semibold text-slate-200">非图片格式</p>
          <p className="text-xs">
            仅支持 PNG、JPG、SVG、WebP 等图片格式产物。
          </p>
        </div>
      </div>
    );
  }

  return (
    <div className="flex-1 h-full w-full overflow-y-auto bg-[#0b0f19] p-6 select-none">
      <div className="grid grid-cols-2 gap-6 h-full">
        {/* 基准版本图片 */}
        <div className="flex flex-col bg-[#111827] border border-[#1e293b] rounded-lg overflow-hidden">
          <div className="bg-[#182234] px-4 py-2 border-b border-[#1e293b] flex items-center justify-between">
            <span className="font-mono text-xs font-semibold text-slate-300">
              基准: {baseVersion}
            </span>
            <span className="text-[10px] text-slate-500 font-mono">{filePath}</span>
          </div>
          <div className="flex-1 flex items-center justify-center p-4 bg-dot-grid overflow-hidden">
            <img
              src={baseImgUrl}
              alt="Base Artifact"
              className="max-h-[500px] max-w-full object-contain rounded shadow"
              onError={(e) => {
                (e.target as HTMLElement).style.display = 'none';
              }}
            />
          </div>
        </div>

        {/* 目标版本图片 */}
        <div className="flex flex-col bg-[#111827] border border-[#1e293b] rounded-lg overflow-hidden">
          <div className="bg-[#182234] px-4 py-2 border-b border-[#1e293b] flex items-center justify-between">
            <span className="font-mono text-xs font-semibold text-emerald-400">
              目标: {targetVersion}
            </span>
            <span className="text-[10px] text-slate-500 font-mono">{filePath}</span>
          </div>
          <div className="flex-1 flex items-center justify-center p-4 bg-dot-grid overflow-hidden">
            <img
              src={targetImgUrl}
              alt="Target Artifact"
              className="max-h-[500px] max-w-full object-contain rounded shadow"
              onError={(e) => {
                (e.target as HTMLElement).style.display = 'none';
              }}
            />
          </div>
        </div>
      </div>
    </div>
  );
};
