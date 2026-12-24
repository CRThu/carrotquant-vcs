import { useEffect, useState } from 'react';

export type ThemePreference = 'system' | 'light' | 'dark';
export type ResolvedTheme = 'light' | 'dark';

const STORAGE_KEY = 'cqvcs_theme';
const DARK_MQ = '(prefers-color-scheme: dark)';

type Listener = (pref: ThemePreference, resolved: ResolvedTheme) => void;
const listeners = new Set<Listener>();

let currentPreference: ThemePreference = 'system';
let mediaQuery: MediaQueryList | null = null;
let initialized = false;

function readStoredPreference(): ThemePreference {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (raw === 'light' || raw === 'dark' || raw === 'system') return raw;
  } catch {
    // 隐私模式/受限环境默认跟随系统
  }
  return 'system';
}

function getSystemIsDark(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
    return true;
  }
  return window.matchMedia(DARK_MQ).matches;
}

export function resolveTheme(pref: ThemePreference): ResolvedTheme {
  if (pref === 'light' || pref === 'dark') return pref;
  return getSystemIsDark() ? 'dark' : 'light';
}

function applyTheme(pref: ThemePreference): ResolvedTheme {
  const resolved = resolveTheme(pref);
  if (typeof document !== 'undefined') {
    document.documentElement.classList.toggle('dark', resolved === 'dark');
  }
  listeners.forEach((fn) => fn(pref, resolved));
  return resolved;
}

export function initTheme(): void {
  if (initialized || typeof window === 'undefined') return;
  initialized = true;
  currentPreference = readStoredPreference();
  applyTheme(currentPreference);

  if (typeof window.matchMedia === 'function') {
    mediaQuery = window.matchMedia(DARK_MQ);
    const onChange = () => {
      if (currentPreference === 'system') {
        applyTheme('system');
      }
    };
    mediaQuery.addEventListener?.('change', onChange);
  }
}

export function setThemePreference(pref: ThemePreference): void {
  currentPreference = pref;
  try {
    window.localStorage.setItem(STORAGE_KEY, pref);
  } catch {
    // 忽略存储写入限制
  }
  applyTheme(pref);
}

export function getThemePreference(): ThemePreference {
  return currentPreference;
}

export function cycleThemePreference(): ThemePreference {
  const order: ThemePreference[] = ['system', 'light', 'dark'];
  const idx = order.indexOf(currentPreference);
  const next = order[(idx + 1) % order.length];
  setThemePreference(next);
  return next;
}

export function useTheme(): {
  preference: ThemePreference;
  resolvedTheme: ResolvedTheme;
  setTheme: (pref: ThemePreference) => void;
  cycleTheme: () => void;
} {
  const [state, setState] = useState<{
    preference: ThemePreference;
    resolvedTheme: ResolvedTheme;
  }>(() => ({
    preference: currentPreference,
    resolvedTheme: resolveTheme(currentPreference),
  }));

  useEffect(() => {
    const onUpdate: Listener = (preference, resolvedTheme) => {
      setState({ preference, resolvedTheme });
    };
    listeners.add(onUpdate);
    setState({
      preference: currentPreference,
      resolvedTheme: resolveTheme(currentPreference),
    });
    return () => {
      listeners.delete(onUpdate);
    };
  }, []);

  return {
    ...state,
    setTheme: setThemePreference,
    cycleTheme: cycleThemePreference,
  };
}
