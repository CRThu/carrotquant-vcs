import { describe, it, expect } from 'vitest';
import {
  flattenObject,
  computeDiffRows,
  getNestedMetricValue,
  resolveMetricFields,
} from '../utils/diffUtils';

describe('Table Diff Extraction & Flattening Tests', () => {
  it('should flatten nested configuration keys correctly', () => {
    const data = {
      model: {
        rf: {
          n_estimators: 100,
          max_depth: 10,
        },
      },
      learning_rate: 0.01,
    };
    const flat = flattenObject(data);
    expect(flat['model.rf.n_estimators']).toBe(100);
    expect(flat['model.rf.max_depth']).toBe(10);
    expect(flat['learning_rate']).toBe(0.01);
  });

  it('should compute status and numerical deltas correctly', () => {
    const base = {
      fast_period: 5,
      leverage: 1.0,
      old_param: 'deprecated',
    };
    const target = {
      fast_period: 5,
      leverage: 1.25,
      new_param: 'enabled',
    };

    const rows = computeDiffRows(base, target);

    const fastRow = rows.find((r) => r.key === 'fast_period')!;
    expect(fastRow.status).toBe('unchanged');

    const levRow = rows.find((r) => r.key === 'leverage')!;
    expect(levRow.status).toBe('modified');
    expect(levRow.diffText).toBe('+0.2500');

    const oldRow = rows.find((r) => r.key === 'old_param')!;
    expect(oldRow.status).toBe('deleted');

    const newRow = rows.find((r) => r.key === 'new_param')!;
    expect(newRow.status).toBe('added');
  });

  it('resolves nested dot-path metrics, literal dot keys, array indices, and missing paths', () => {
    const data = {
      'flat.key': 42,
      meta: { kind: 2, empty: null },
      series: [{ val: 1.5 }, { val: 2.5 }],
    };
    expect(getNestedMetricValue(data, 'flat.key')).toBe(42);
    expect(getNestedMetricValue(data, 'meta.kind')).toBe(2);
    expect(getNestedMetricValue(data, 'series.1.val')).toBe(2.5);
    expect(getNestedMetricValue(data, 'meta.empty.deep')).toBeUndefined();
    expect(getNestedMetricValue(data, 'nonexistent.a')).toBeUndefined();
    expect(getNestedMetricValue(null, 'meta.kind')).toBeUndefined();

    const cfg = {
      source_file: 'out/summary.json',
      match_key: 'meta.kind',
      fields: [{ key: 'flat.key', label: 'Default' }],
      profiles: {
        '2': [{ key: 'series.1.val', label: 'P2' }],
      },
    };
    expect(resolveMetricFields(data, cfg)).toEqual([{ key: 'series.1.val', label: 'P2' }]);
    expect(resolveMetricFields({ meta: { kind: 'other' } }, cfg)).toEqual([
      { key: 'flat.key', label: 'Default' },
    ]);
    expect(resolveMetricFields(data, undefined)).toEqual([]);
  });
});
