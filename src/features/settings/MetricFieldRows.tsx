import React from 'react';
import { Trash2 } from 'lucide-react';
import { MetricFieldConfig } from '../../types';

interface MetricFieldRowsProps {
  fields: MetricFieldConfig[];
  compact?: boolean;
  onChange: (next: MetricFieldConfig[]) => void;
}

/// 复用的指标字段行编辑器（供默认字段与 Profile 分组共用）
export const MetricFieldRows: React.FC<MetricFieldRowsProps> = ({
  fields,
  compact = false,
  onChange,
}) => {
  const inputPad = compact ? 'px-2 py-1' : 'px-2.5 py-1';
  const iconCls = compact ? 'w-3 h-3' : 'w-3.5 h-3.5';

  const updateField = (idx: number, patch: Partial<MetricFieldConfig>) => {
    onChange(fields.map((item, i) => (i === idx ? { ...item, ...patch } : item)));
  };

  return (
    <>
      {fields.map((field, idx) => (
        <div
          key={idx}
          className={
            compact
              ? 'flex items-center space-x-2'
              : 'flex items-center space-x-2 bg-[#0b0f19] p-2 rounded-lg border border-slate-800'
          }
        >
          <input
            type="text"
            value={field.key}
            onChange={(e) => updateField(idx, { key: e.target.value })}
            placeholder="键名 / dot.path"
            className={`flex-1 bg-[#111827] border border-slate-700/80 rounded ${inputPad} text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500`}
          />
          <input
            type="text"
            value={field.label}
            onChange={(e) => updateField(idx, { label: e.target.value })}
            placeholder="标签"
            className={`flex-1 bg-[#111827] border border-slate-700/80 rounded ${inputPad} text-xs text-slate-100 focus:outline-none focus:border-emerald-500`}
          />
          <select
            value={field.format || 'number'}
            onChange={(e) => updateField(idx, { format: e.target.value })}
            className="bg-[#111827] border border-slate-700/80 rounded px-2 py-1 text-xs text-slate-300 focus:outline-none focus:border-emerald-500"
          >
            <option value="number">数值</option>
            <option value="percent">百分比</option>
            <option value="currency">金额</option>
          </select>
          <button
            type="button"
            onClick={() => onChange(fields.filter((_, i) => i !== idx))}
            className="p-1 text-slate-500 hover:text-rose-400 hover:bg-rose-950/60 rounded transition-colors"
            title="删除字段"
          >
            <Trash2 className={iconCls} />
          </button>
        </div>
      ))}
    </>
  );
};
