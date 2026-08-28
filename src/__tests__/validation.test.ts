import { describe, it, expect } from 'vitest';

describe('Version & Model Validation Tests', () => {
  const ALIAS_REGEX = /^[a-zA-Z0-9_-]+$/;

  it('should accept valid strategy version aliases', () => {
    expect(ALIAS_REGEX.test('baseline')).toBe(true);
    expect(ALIAS_REGEX.test('rsi_filter_v2')).toBe(true);
    expect(ALIAS_REGEX.test('atr-dynamic-stop')).toBe(true);
    expect(ALIAS_REGEX.test('alpha_101_v3')).toBe(true);
  });

  it('should reject invalid strategy version aliases', () => {
    expect(ALIAS_REGEX.test('')).toBe(false);
    expect(ALIAS_REGEX.test('rsi filter')).toBe(false); // Space
    expect(ALIAS_REGEX.test('rsi@filter')).toBe(false); // Special char
    expect(ALIAS_REGEX.test('strategy#1')).toBe(false); // Hash
    expect(ALIAS_REGEX.test('策略中文别名')).toBe(false); // Non-ascii
    expect(ALIAS_REGEX.test('rsi/subbranch')).toBe(false); // Slash
  });

  it('should validate multi-parent merge requirement', () => {
    const validateParents = (parents: string[]) => {
      if (parents.length < 2) {
        return '多父合并必须至少选择 2 个父版本节点';
      }
      return null;
    };

    expect(validateParents([])).toBe('多父合并必须至少选择 2 个父版本节点');
    expect(validateParents(['v1_base'])).toBe('多父合并必须至少选择 2 个父版本节点');
    expect(validateParents(['v1_base', 'v2_rsi'])).toBeNull();
    expect(validateParents(['v1_base', 'v2_rsi', 'v3_atr'])).toBeNull();
  });

  it('should generate valid neutral code pairs with adjective and noun', async () => {
    const { generateNeutralCode } = await import('../utils/generators');
    for (let i = 0; i < 50; i++) {
      const code = generateNeutralCode();
      expect(code).toMatch(/^[a-z]+_[a-z]+$/);
      expect(ALIAS_REGEX.test(code)).toBe(true);
      const parts = code.split('_');
      expect(parts.length).toBe(2);
      expect(parts[0].length).toBeGreaterThan(0);
      expect(parts[1].length).toBeGreaterThan(0);
    }
  });
});
