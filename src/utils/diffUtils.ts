/**
 * CarrotQuant VCS - Diff 与格式化纯函数工具集
 * 遵循单一事实来源 (SSOT) 与纯函数原则
 */

import type { MetricDisplayConfig, MetricFieldConfig } from '../types';

export interface DiffRow {
  key: string;
  baseVal: any;
  targetVal: any;
  status: 'added' | 'deleted' | 'modified' | 'unchanged';
  diffText?: string;
}

/**
 * 递归扁平化嵌套对象为 dot.separated.key（检测循环引用，同时允许共享非循环锚点）
 */
export function flattenObject(
  obj: any,
  prefix = '',
  seen: WeakSet<object> = new WeakSet()
): Record<string, any> {
  const result: Record<string, any> = {};
  if (!obj || typeof obj !== 'object') {
    if (prefix) result[prefix] = obj;
    return result;
  }

  if (seen.has(obj)) {
    throw new Error('检测到循环引用结构');
  }
  seen.add(obj);
  try {
    for (const [k, v] of Object.entries(obj)) {
      const keyPath = prefix ? `${prefix}.${k}` : k;
      if (v && typeof v === 'object' && !Array.isArray(v)) {
        Object.assign(result, flattenObject(v, keyPath, seen));
      } else {
        result[keyPath] = v;
      }
    }
  } finally {
    seen.delete(obj);
  }
  return result;
}

/**
 * 安全序列化（使用祖先栈区分真正环与数组内非循环共享 YAML 锚点）
 */
export function safeStringify(value: unknown): string {
  const ancestors: object[] = [];
  return JSON.stringify(value, function (_key, val) {
    if (typeof val !== 'object' || val === null) {
      return val;
    }
    while (ancestors.length > 0 && ancestors[ancestors.length - 1] !== this) {
      ancestors.pop();
    }
    if (ancestors.includes(val)) {
      return '[Circular]';
    }
    ancestors.push(val);
    return val;
  });
}

/**
 * 计算两个结构化对象扁平化后的全量属性比对行
 */
export function computeDiffRows(baseObj: any, targetObj: any): DiffRow[] {
  const flatBase = flattenObject(baseObj);
  const flatTarget = flattenObject(targetObj);
  const allKeys = Array.from(new Set([...Object.keys(flatBase), ...Object.keys(flatTarget)])).sort();

  return allKeys.map((key) => {
    const bVal = flatBase[key];
    const tVal = flatTarget[key];

    let status: DiffRow['status'] = 'unchanged';
    let diffText: string | undefined;

    if (bVal === undefined && tVal !== undefined) {
      status = 'added';
    } else if (bVal !== undefined && tVal === undefined) {
      status = 'deleted';
    } else if (safeStringify(bVal) !== safeStringify(tVal)) {
      status = 'modified';
      if (typeof bVal === 'number' && typeof tVal === 'number') {
        const delta = tVal - bVal;
        diffText = delta > 0 ? `+${delta.toFixed(4)}` : delta.toFixed(4);
      }
    }

    return {
      key,
      baseVal: bVal,
      targetVal: tVal,
      status,
      diffText,
    };
  });
}

/**
 * 按点分路径读取嵌套指标值（优先直查同名扁平键，兼容嵌套对象与数组索引）
 */
export function getNestedMetricValue(obj: any, path: string): any {
  if (!obj || typeof obj !== 'object' || !path) return undefined;
  if (Object.prototype.hasOwnProperty.call(obj, path)) {
    return obj[path];
  }
  const segments = path.split('.');
  let current: any = obj;
  for (const seg of segments) {
    if (current === null || current === undefined || typeof current !== 'object') {
      return undefined;
    }
    if (!Object.prototype.hasOwnProperty.call(current, seg)) {
      return undefined;
    }
    current = current[seg];
  }
  return current;
}

/**
 * 依据可选 match_key / profiles 解析当前版本应展示的指标字段（未命中回退默认 fields）
 */
export function resolveMetricFields(
  metrics: any,
  config?: MetricDisplayConfig
): MetricFieldConfig[] {
  if (!config) return [];
  if (config.match_key && config.profiles && metrics && typeof metrics === 'object') {
    const matched = getNestedMetricValue(metrics, config.match_key);
    if (matched !== undefined && matched !== null) {
      const profileKey = String(matched);
      if (Object.prototype.hasOwnProperty.call(config.profiles, profileKey)) {
        return config.profiles[profileKey];
      }
    }
  }
  return config.fields || [];
}

/**
 * 指标数值格式化工具
 */
export function formatMetricValue(val: any, format?: string): string {
  if (val === undefined || val === null) return '-';
  const num = Number(val);
  if (isNaN(num)) return String(val);

  if (format === 'percent') {
    return `${(num * 100).toFixed(1)}%`;
  }
  if (format === 'currency') {
    return `¥${num.toLocaleString('zh-CN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
  }
  if (format === 'number' || !format) {
    return num.toFixed(2);
  }
  return String(val);
}
