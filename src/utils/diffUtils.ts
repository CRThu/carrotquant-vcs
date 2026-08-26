/**
 * CarrotQuant VCS - Diff 与格式化纯函数工具集
 * 遵循单一事实来源 (SSOT) 与纯函数原则
 */

export interface DiffRow {
  key: string;
  baseVal: any;
  targetVal: any;
  status: 'added' | 'deleted' | 'modified' | 'unchanged';
  diffText?: string;
}

/**
 * 递归扁平化嵌套对象为 dot.separated.key
 */
export function flattenObject(obj: any, prefix = ''): Record<string, any> {
  const result: Record<string, any> = {};
  if (!obj || typeof obj !== 'object') {
    if (prefix) result[prefix] = obj;
    return result;
  }

  for (const [k, v] of Object.entries(obj)) {
    const keyPath = prefix ? `${prefix}.${k}` : k;
    if (v && typeof v === 'object' && !Array.isArray(v)) {
      Object.assign(result, flattenObject(v, keyPath));
    } else {
      result[keyPath] = v;
    }
  }
  return result;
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
    } else if (JSON.stringify(bVal) !== JSON.stringify(tVal)) {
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
