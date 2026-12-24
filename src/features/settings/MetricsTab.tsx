import React from 'react';
import { Plus, SlidersHorizontal, Trash2 } from 'lucide-react';
import { MetricDisplayConfig } from '../../types';
import { MetricFieldRows } from './MetricFieldRows';

interface MetricsTabProps {
  metricConfig: MetricDisplayConfig;
  setMetricConfig: (cfg: MetricDisplayConfig) => void;
  newProfileKey: string;
  setNewProfileKey: (k: string) => void;
}

export const MetricsTab: React.FC<MetricsTabProps> = ({
  metricConfig,
  setMetricConfig,
  newProfileKey,
  setNewProfileKey,
}) => {
  const handleAddProfile = () => {
    const key = newProfileKey.trim();
    if (!key || Object.prototype.hasOwnProperty.call(metricConfig.profiles || {}, key)) return;
    setMetricConfig({
      ...metricConfig,
      profiles: {
        ...(metricConfig.profiles || {}),
        [key]: [{ key: '', label: '', format: 'number' }],
      },
    });
    setNewProfileKey('');
  };

  const handleDeleteProfile = (profileKey: string) => {
    const nextProfiles = { ...(metricConfig.profiles || {}) };
    delete nextProfiles[profileKey];
    setMetricConfig({
      ...metricConfig,
      profiles: Object.keys(nextProfiles).length > 0 ? nextProfiles : undefined,
    });
  };

  return (
    <div className="space-y-4">
      <div className="space-y-1.5">
        <div className="flex items-center justify-between">
          <label className="text-ink font-semibold flex items-center space-x-1.5">
            <SlidersHorizontal className="w-3.5 h-3.5 text-ink-muted" />
            <span>展示指标</span>
          </label>
          <button
            type="button"
            onClick={() =>
              setMetricConfig({
                ...metricConfig,
                fields: [...metricConfig.fields, { key: '', label: '', format: 'number' }],
              })
            }
            className="text-xs text-accent hover:underline flex items-center space-x-1 font-medium"
          >
            <Plus className="w-3.5 h-3.5" />
            <span>添加指标</span>
          </button>
        </div>
        <p className="text-[11px] text-ink-muted">配置拓扑卡片展示的关键指标来源及格式。</p>
      </div>

      <div className="space-y-1">
        <label className="text-ink-muted text-[11px]">指标文件路径</label>
        <input
          type="text"
          value={metricConfig.source_file}
          onChange={(e) => setMetricConfig({ ...metricConfig, source_file: e.target.value })}
          placeholder="指标文件路径"
          className="w-full bg-canvas border border-line rounded px-3 py-1.5 text-xs text-ink font-mono focus:outline-none focus:border-accent"
        />
      </div>

      <div className="space-y-2">
        <div className="text-ink-muted text-[11px]">默认字段（支持点分路径，如 a.b.c）</div>
        <MetricFieldRows
          fields={metricConfig.fields}
          onChange={(next) => setMetricConfig({ ...metricConfig, fields: next })}
        />
        {metricConfig.fields.length === 0 && (
          <div className="p-4 text-center text-ink-muted bg-canvas rounded-lg border border-line">
            暂未配置默认展示指标字段
          </div>
        )}
      </div>

      <div className="space-y-3 pt-3 border-t border-line">
        <div className="space-y-1">
          <label className="text-ink-muted text-[11px]">分类匹配键路径（可选）</label>
          <input
            type="text"
            value={metricConfig.match_key || ''}
            onChange={(e) => setMetricConfig({ ...metricConfig, match_key: e.target.value })}
            placeholder="例如 meta.kind（未命中时回退默认字段）"
            className="w-full bg-canvas border border-line rounded px-3 py-1.5 text-xs text-ink font-mono focus:outline-none focus:border-accent"
          />
        </div>

        <div className="space-y-2">
          <div className="flex items-center space-x-2">
            <input
              type="text"
              value={newProfileKey}
              onChange={(e) => setNewProfileKey(e.target.value)}
              placeholder="新分组匹配值"
              className="flex-1 bg-canvas border border-line rounded px-2.5 py-1 text-xs text-ink font-mono focus:outline-none focus:border-accent"
            />
            <button
              type="button"
              disabled={!newProfileKey.trim()}
              onClick={handleAddProfile}
              className="px-2.5 py-1 bg-surface hover:bg-hover disabled:opacity-40 text-accent border border-line rounded text-xs flex items-center space-x-1 transition-colors"
            >
              <Plus className="w-3.5 h-3.5" />
              <span>添加分组</span>
            </button>
          </div>

          {Object.entries(metricConfig.profiles || {}).map(([profileKey, fields]) => (
            <div key={profileKey} className="bg-canvas border border-line rounded-lg p-2.5 space-y-2">
              <div className="flex items-center justify-between">
                <span className="font-mono text-[11px] font-semibold text-accent truncate">
                  {profileKey}
                </span>
                <div className="flex items-center space-x-2">
                  <button
                    type="button"
                    onClick={() =>
                      setMetricConfig({
                        ...metricConfig,
                        profiles: {
                          ...(metricConfig.profiles || {}),
                          [profileKey]: [...fields, { key: '', label: '', format: 'number' }],
                        },
                      })
                    }
                    className="text-[11px] text-accent hover:underline flex items-center space-x-0.5"
                  >
                    <Plus className="w-3 h-3" />
                    <span>添加字段</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => handleDeleteProfile(profileKey)}
                    className="p-1 text-ink-muted hover:text-danger-fg hover:bg-danger-soft rounded transition-colors"
                    title="删除分组"
                  >
                    <Trash2 className="w-3 h-3" />
                  </button>
                </div>
              </div>
              <MetricFieldRows
                fields={fields}
                compact
                onChange={(nextFields) =>
                  setMetricConfig({
                    ...metricConfig,
                    profiles: {
                      ...(metricConfig.profiles || {}),
                      [profileKey]: nextFields,
                    },
                  })
                }
              />
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};
