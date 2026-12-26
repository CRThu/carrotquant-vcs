import { describe, it, expect } from 'vitest';
import { VERSION_NAME_REGEX, RESERVED_REF_REGEX, isReservedRefName, validateVersionName } from '../utils/validation';

describe('Version & Model Validation Tests', () => {
  it('should accept valid version dir names via validateVersionName', () => {
    for (const valid of ['baseline', 'rsi_filter_v2', 'atr-dynamic-stop', 'alpha_101_v3', '  trimmed_ok  ']) {
      expect(VERSION_NAME_REGEX.test(valid.trim())).toBe(true);
      expect(validateVersionName(valid)).toBeNull();
    }
  });

  it('should reject empty and whitespace-only names with custom label', () => {
    expect(validateVersionName('')).toBe('目录名不能为空');
    expect(validateVersionName('   ', '目录名')).toBe('目录名不能为空');
  });

  it('should reject invalid characters in version dir names', () => {
    for (const invalid of ['rsi filter', 'rsi@filter', 'strategy#1', '策略中文别名', 'rsi/subbranch', 'a.b']) {
      expect(VERSION_NAME_REGEX.test(invalid)).toBe(false);
      expect(validateVersionName(invalid, '目录名')).toBe(
        '目录名仅支持英文字母、数字、下划线(_)与短横线(-)'
      );
    }
  });

  it('should reject reserved ref names HEAD and v{N}', () => {
    for (const reserved of ['HEAD', 'head', 'v1', 'V2', 'v123']) {
      expect(RESERVED_REF_REGEX.test(reserved)).toBe(true);
      expect(isReservedRefName(reserved)).toBe(true);
      expect(validateVersionName(reserved, '目录名')).toBe('目录名不能使用保留引用名 HEAD 或 v{N}');
    }
    expect(isReservedRefName('v1_baseline')).toBe(false);
  });
});
