import { describe, it, expect } from 'vitest';
import { formatMetricValue } from '../utils/diffUtils';

describe('Metric Formatter Utility Tests', () => {
  it('should handle undefined or null gracefully', () => {
    expect(formatMetricValue(undefined)).toBe('-');
    expect(formatMetricValue(null)).toBe('-');
  });

  it('should format numbers with default 2 decimal places', () => {
    expect(formatMetricValue(1.8543)).toBe('1.85');
    expect(formatMetricValue('2.5')).toBe('2.50');
    expect(formatMetricValue(0)).toBe('0.00');
  });

  it('should format percent values correctly', () => {
    expect(formatMetricValue(0.125, 'percent')).toBe('12.5%');
    expect(formatMetricValue(0.0824, 'percent')).toBe('8.2%');
    expect(formatMetricValue(0, 'percent')).toBe('0.0%');
  });

  it('should format currency values correctly', () => {
    expect(formatMetricValue(12500.5, 'currency')).toBe('¥12,500.50');
    expect(formatMetricValue(1000000, 'currency')).toBe('¥1,000,000.00');
  });

  it('should fallback for non-numerical strings', () => {
    expect(formatMetricValue('N/A')).toBe('N/A');
    expect(formatMetricValue('invalid', 'percent')).toBe('invalid');
  });
});
