import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import path from 'path';
import fs from 'fs';
import os from 'os';

function getBackendPort(): number {
  if (process.env.VCS_BACKEND_PORT) {
    const p = parseInt(process.env.VCS_BACKEND_PORT, 10);
    if (!isNaN(p)) return p;
  }
  try {
    const home = os.homedir();
    const configPath =
      process.env.CARROTQUANT_VCS_CONFIG_PATH ||
      path.join(home, '.carrotquant', 'vcs', 'config.yaml');
    if (fs.existsSync(configPath)) {
      const content = fs.readFileSync(configPath, 'utf-8');
      const match = content.match(/server_port:\s*(\d+)/);
      if (match) {
        return parseInt(match[1], 10);
      }
    }
  } catch (e) {
    // fallback to default port
  }
  return 28888;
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

