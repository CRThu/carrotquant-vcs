import { describe, it, expect } from 'vitest';
import { formatMetricValue } from '../utils/diffUtils';

describe('Metric Formatter Utility Tests', () => {
  it('should handle undefined or null gracefully', () => {
    expect(formatMetricValue(undefined)).toBe('-');
    expect(formatMetricValue(null)).toBe('-');
  });

  it('should preserve raw numeric and string values without guessing precision or currency', () => {
    expect(formatMetricValue(1.8543)).toBe('1.8543');
    expect(formatMetricValue(0.0321)).toBe('0.0321');
    expect(formatMetricValue('2.5')).toBe('2.5');
    expect(formatMetricValue(0)).toBe('0');
    expect(formatMetricValue('N/A')).toBe('N/A');
  });

  it('should stringify object values safely', () => {
    expect(formatMetricValue({ a: 1 })).toBe('{"a":1}');
  });
});
