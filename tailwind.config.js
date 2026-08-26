/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{js,ts,jsx,tsx}'],
  darkMode: 'class',
  theme: {
    extend: {
      colors: {
        background: '#0b0f19',
        surface: {
          DEFAULT: '#111827',
          hover: '#1f2937',
          active: '#374151',
        },
        border: {
          DEFAULT: '#1e293b',
          muted: '#182234',
        },
        branch: {
          main: '#10b981',
          amber: '#f59e0b',
          blue: '#3b82f6',
          purple: '#8b5cf6',
          rose: '#f43f5e',
        },
      },
      fontFamily: {
        sans: ['Inter', '-apple-system', 'BlinkMacSystemFont', 'Segoe UI', 'Roboto', 'sans-serif'],
        mono: ['JetBrains Mono', 'Fira Code', 'Cascadia Code', 'Consolas', 'monospace'],
      },
    },
  },
  plugins: [],
};
