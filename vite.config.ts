import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import path from 'path';

function getBackendPort(): number {
  const raw = process.env.VCS_BACKEND_PORT;
  const p = raw ? parseInt(raw, 10) : NaN;
  return Number.isInteger(p) && p >= 1 && p <= 65535 ? p : 28888;
}

// https://vitejs.dev/config/
export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      '@': path.resolve(__dirname, './src'),
    },
  },
  server: {
    port: 5173,
    strictPort: true,
    watch: {
      // 忽略 Rust 构建产物与测试策略目录，防止 Windows 独占锁 (EBUSY) 冲突
      ignored: [
        '**/src-tauri/**',
        '**/bin/**',
        '**/target/**',
        '**/.trash/**',
        '**/strategies/**',
        '**/demo_workspace/**',
      ],
    },
    proxy: {
      '/api': {
        target: `http://127.0.0.1:${getBackendPort()}`,
        changeOrigin: true,
      },
    },
  },
  clearScreen: false,
  envPrefix: ['VITE_', 'TAURI_'],
  // @ts-ignore
  test: {
    globals: true,
    environment: 'jsdom',
    setupFiles: ['./src/__tests__/setup.ts'],
    exclude: ['**/node_modules/**', '**/dist/**', 'e2e/**'],
    coverage: {
      provider: 'v8',
      include: ['src/**/*.{ts,tsx}'],
      exclude: ['src/main.tsx', 'src/types/**', 'src/__tests__/**'],
    },
  },
});

