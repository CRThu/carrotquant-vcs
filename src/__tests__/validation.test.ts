import { describe, it, expect } from 'vitest';
import { VERSION_NAME_REGEX, validateVersionName } from '../utils/validation';

describe('Version & Model Validation Tests', () => {
  it('should accept valid strategy version names via validateVersionName', () => {
    for (const valid of ['baseline', 'rsi_filter_v2', 'atr-dynamic-stop', 'alpha_101_v3', '  trimmed_ok  ']) {
      expect(VERSION_NAME_REGEX.test(valid.trim())).toBe(true);
      expect(validateVersionName(valid)).toBeNull();
    }
  });

  it('should reject empty and whitespace-only names with custom label', () => {
    expect(validateVersionName('')).toBe('策略名称不能为空');
    expect(validateVersionName('   ', '目录名')).toBe('目录名不能为空');
  });

  it('should reject invalid characters in strategy version names', () => {
    for (const invalid of ['rsi filter', 'rsi@filter', 'strategy#1', '策略中文别名', 'rsi/subbranch', 'a.b']) {
      expect(VERSION_NAME_REGEX.test(invalid)).toBe(false);
      expect(validateVersionName(invalid, '版本名')).toBe(
        '版本名仅支持英文字母、数字、下划线(_)与短横线(-)'
      );
    }
  });

  it('should generate valid neutral code pairs with adjective and noun', async () => {
    const { generateNeutralCode } = await import('../utils/generators');
    for (let i = 0; i < 50; i++) {
      const code = generateNeutralCode();
      expect(code).toMatch(/^[a-z]+_[a-z]+$/);
      expect(VERSION_NAME_REGEX.test(code)).toBe(true);
      const parts = code.split('_');
      expect(parts.length).toBe(2);
      expect(parts[0].length).toBeGreaterThan(0);
      expect(parts[1].length).toBeGreaterThan(0);
    }
  });
});
