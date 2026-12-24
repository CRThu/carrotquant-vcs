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
        baseObj = yaml.parse(baseContent) || {};
        targetObj = yaml.parse(targetContent) || {};
      }
    } catch {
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
      <div className="flex-1 h-full flex flex-col items-center justify-center p-8 text-center text-ink-muted select-none">
        <div className="bg-surface border border-line rounded-xl p-8 max-w-md space-y-2">
          <p className="font-semibold text-ink">非结构化文件</p>
          <p className="text-xs">{parseError}</p>
        </div>
      </div>
    );
  }

  return (
    <div className="flex-1 h-full w-full overflow-y-auto bg-canvas p-3 select-none font-mono text-xs tabular-nums">
      <div className="border border-line rounded-lg overflow-hidden bg-surface">
        <table className="w-full table-fixed text-left border-collapse">
          <thead>
            <tr className="bg-subtle border-b border-line text-ink-muted font-semibold text-[11px]">
              <th className="py-2 px-3 w-1/3">参数项 (Key)</th>
              <th className="py-2 px-3 w-1/4">基准值 (Base)</th>
              <th className="py-2 px-3 w-1/4">目标值 (Target)</th>
              <th className="py-2 px-3 text-center">状态 / 差值</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-line-muted">
            {rows.map((row) => {
              const isModified = row.status === 'modified';
              const isAdded = row.status === 'added';
              const isDeleted = row.status === 'deleted';

              return (
                <tr
                  key={row.key}
                  className={`hover:bg-hover transition-colors ${
                    isModified
                      ? 'bg-warn-soft/50'
                      : isAdded
                      ? 'bg-good-soft/50'
                      : isDeleted
                      ? 'bg-danger-soft/50'
                      : ''
                  }`}
                >
                  <td className="py-1.5 px-3 font-semibold text-ink truncate">{row.key}</td>
                  <td
                    className={`py-1.5 px-3 truncate ${
                      isDeleted || isModified ? 'text-danger-fg line-through' : 'text-ink-muted'
                    }`}
                  >
                    {row.baseVal === undefined ? '-' : safeStringify(row.baseVal)}
                  </td>
                  <td
                    className={`py-1.5 px-3 truncate font-medium ${
                      isAdded || isModified ? 'text-good-fg' : 'text-ink-secondary'
                    }`}
                  >
                    {row.targetVal === undefined ? '-' : safeStringify(row.targetVal)}
                  </td>
                  <td className="py-1.5 px-3 text-center">
                    {isAdded && (
                      <span className="px-2 py-0.5 bg-good-soft text-good-fg border border-good-border rounded text-[10px]">
                        新增
                      </span>
                    )}
                    {isDeleted && (
                      <span className="px-2 py-0.5 bg-danger-soft text-danger-fg border border-danger-border rounded text-[10px]">
                        删除
                      </span>
                    )}
                    {isModified && (
                      <div className="flex items-center justify-center space-x-1.5">
                        <span className="px-1.5 py-0.5 bg-warn-soft text-warn-fg border border-warn-border rounded text-[10px]">
                          变更
                        </span>
                        {row.diffText && (
                          <span
                            className={`text-[10px] font-bold ${
                              row.diffText.startsWith('+') ? 'text-good-fg' : 'text-danger-fg'
                            }`}
                          >
                            {row.diffText}
                          </span>
                        )}
                      </div>
                    )}
                    {row.status === 'unchanged' && (
                      <span className="text-[10px] text-ink-muted">一致</span>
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
