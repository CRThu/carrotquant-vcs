import React, { useMemo } from 'react';
import yaml from 'yaml';
import { computeDiffRows, DiffRow, safeStringify } from '../../utils/diffUtils';

interface TableDiffViewProps {
  baseContent: string;
  targetContent: string;
  filename: string;
  isBinary?: boolean;
}

export const TableDiffView: React.FC<TableDiffViewProps> = ({
  baseContent,
  targetContent,
  filename,
  isBinary = false,
}) => {
  const { rows, parseError } = useMemo(() => {
    if (isBinary) {
      return {
        rows: [] as DiffRow[],
        parseError: '二进制文件不支持参数表格对比，请切换至「图表产物」或「代码对比」。',
      };
    }

    let baseObj: any = null;
    let targetObj: any = null;

    try {
      if (filename.endsWith('.json')) {
        baseObj = baseContent.trim() ? JSON.parse(baseContent) : {};
        targetObj = targetContent.trim() ? JSON.parse(targetContent) : {};
      } else if (filename.endsWith('.yaml') || filename.endsWith('.yml')) {
        baseObj = baseContent.trim() ? yaml.parse(baseContent) : {};
        targetObj = targetContent.trim() ? yaml.parse(targetContent) : {};
      } else {
        // 尝试 YAML 容错解析
        baseObj = yaml.parse(baseContent) || {};
        targetObj = yaml.parse(targetContent) || {};
      }
    } catch (e: any) {
      return {
        rows: [] as DiffRow[],
        parseError: '非 YAML / JSON 结构化数据，请切换至「代码对比」。',
      };
    }

    const isPlainObject = (v: unknown) => v !== null && typeof v === 'object' && !Array.isArray(v);
    if (!isPlainObject(baseObj) || !isPlainObject(targetObj)) {
      return {
        rows: [] as DiffRow[],
        parseError: '非 YAML / JSON 对象结构，请切换至「代码对比」。',
      };
    }

    try {
      const tableRows = computeDiffRows(baseObj, targetObj);
      return { rows: tableRows, parseError: null };
    } catch {
      return {
        rows: [] as DiffRow[],
        parseError: '参数文件包含循环引用或无法展开的结构，请切换至「代码对比」。',
      };
    }
  }, [baseContent, targetContent, filename, isBinary]);

  if (parseError) {
    return (
      <div className="flex-1 h-full flex flex-col items-center justify-center p-8 text-center text-slate-400 select-none">
        <div className="bg-[#111827] border border-[#1e293b] rounded-xl p-8 max-w-md space-y-2">
          <p className="font-semibold text-slate-200">非结构化文件</p>
          <p className="text-xs">{parseError}</p>
        </div>
      </div>
    );
  }

  return (
    <div className="flex-1 h-full w-full overflow-y-auto bg-[#0b0f19] p-4 select-none font-mono text-xs">
      <div className="border border-[#1e293b] rounded-lg overflow-hidden bg-[#111827]">
        <table className="w-full table-fixed text-left border-collapse">
          <thead>
            <tr className="bg-[#182234] border-b border-[#1e293b] text-slate-400 font-semibold text-[11px]">
              <th className="py-2.5 px-4 w-1/3">参数项 (Key)</th>
              <th className="py-2.5 px-4 w-1/4">基准值 (Base)</th>
              <th className="py-2.5 px-4 w-1/4">目标值 (Target)</th>
              <th className="py-2.5 px-4 text-center">状态 / 差值</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-[#1e293b]/70">
            {rows.map((row) => {
              const isModified = row.status === 'modified';
              const isAdded = row.status === 'added';
              const isDeleted = row.status === 'deleted';

              return (
                <tr
                  key={row.key}
                  className={`hover:bg-slate-800/50 transition-colors ${
                    isModified
                      ? 'bg-amber-950/20'
                      : isAdded
                      ? 'bg-emerald-950/20'
                      : isDeleted
                      ? 'bg-rose-950/20'
                      : ''
                  }`}
                >
                  <td className="py-2.5 px-4 font-semibold text-slate-200 truncate">{row.key}</td>
                  <td
                    className={`py-2.5 px-4 truncate ${
                      isDeleted || isModified ? 'text-rose-400 line-through' : 'text-slate-400'
                    }`}
                  >
                    {row.baseVal === undefined ? '-' : safeStringify(row.baseVal)}
                  </td>
                  <td
                    className={`py-2.5 px-4 truncate font-medium ${
                      isAdded || isModified ? 'text-emerald-400' : 'text-slate-300'
                    }`}
                  >
                    {row.targetVal === undefined ? '-' : safeStringify(row.targetVal)}
                  </td>
                  <td className="py-2.5 px-4 text-center">
                    {isAdded && (
                      <span className="px-2 py-0.5 bg-emerald-950 text-emerald-400 border border-emerald-800 rounded text-[10px]">
                        新增
                      </span>
                    )}
                    {isDeleted && (
                      <span className="px-2 py-0.5 bg-rose-950 text-rose-400 border border-rose-800 rounded text-[10px]">
                        删除
                      </span>
                    )}
                    {isModified && (
                      <div className="flex items-center justify-center space-x-1.5">
                        <span className="px-1.5 py-0.5 bg-amber-950 text-amber-400 border border-amber-800 rounded text-[10px]">
                          变更
                        </span>
                        {row.diffText && (
                          <span
                            className={`text-[10px] font-bold ${
                              row.diffText.startsWith('+') ? 'text-emerald-400' : 'text-rose-400'
                            }`}
                          >
                            {row.diffText}
                          </span>
                        )}
                      </div>
                    )}
                    {row.status === 'unchanged' && (
                      <span className="text-[10px] text-slate-600">一致</span>
                    )}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
};
