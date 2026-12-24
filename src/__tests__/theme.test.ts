import { describe, it, expect, beforeEach, vi } from 'vitest';
import {
  getThemePreference,
  setThemePreference,
  cycleThemePreference,
  resolveTheme,
} from '../utils/theme';

describe('Theme Utility (system / light / dark)', () => {
  beforeEach(() => {
    window.localStorage.clear();
    document.documentElement.classList.remove('dark');
    vi.restoreAllMocks();
  });

  it('persists explicit light and dark preferences and updates html.dark', () => {
    setThemePreference('dark');
    expect(getThemePreference()).toBe('dark');
    expect(window.localStorage.getItem('cqvcs_theme')).toBe('dark');
    expect(document.documentElement.classList.contains('dark')).toBe(true);
    expect(resolveTheme('dark')).toBe('dark');

    setThemePreference('light');
    expect(getThemePreference()).toBe('light');
    expect(window.localStorage.getItem('cqvcs_theme')).toBe('light');
    expect(document.documentElement.classList.contains('dark')).toBe(false);
    expect(resolveTheme('light')).toBe('light');
  });

  it('cycles through system -> light -> dark -> system', () => {
    setThemePreference('system');
    expect(cycleThemePreference()).toBe('light');
    expect(cycleThemePreference()).toBe('dark');
    expect(cycleThemePreference()).toBe('system');
  });
});
