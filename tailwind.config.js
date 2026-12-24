/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{js,ts,jsx,tsx}'],
  darkMode: 'class',
  theme: {
    extend: {
      colors: {
        canvas: 'var(--bg-canvas)',
        surface: 'var(--bg-surface)',
        subtle: 'var(--bg-subtle)',
        hover: 'var(--bg-hover)',
        line: {
          DEFAULT: 'var(--border-default)',
          muted: 'var(--border-muted)',
        },
        ink: {
          DEFAULT: 'var(--text-primary)',
          secondary: 'var(--text-secondary)',
          muted: 'var(--text-muted)',
        },
        accent: {
          DEFAULT: 'var(--accent)',
          hover: 'var(--accent-hover)',
          soft: 'var(--accent-soft)',
          border: 'var(--accent-border)',
        },
        good: {
          fg: 'var(--good-fg)',
          soft: 'var(--good-soft)',
          border: 'var(--good-border)',
        },
        warn: {
          fg: 'var(--warn-fg)',
          soft: 'var(--warn-soft)',
          border: 'var(--warn-border)',
        },
        danger: {
          fg: 'var(--danger-fg)',
          soft: 'var(--danger-soft)',
          border: 'var(--danger-border)',
        },
      },
      fontFamily: {
        sans: ['-apple-system', 'BlinkMacSystemFont', 'Segoe UI', 'Roboto', 'sans-serif'],
        mono: ['Cascadia Code', 'Fira Code', 'Consolas', 'monospace'],
      },
    },
  },
  plugins: [],
};
