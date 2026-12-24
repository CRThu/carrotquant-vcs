import os from 'os';
import path from 'path';
import { defineConfig } from '@playwright/test';

const BACKEND_PORT = '38888';
const FRONTEND_PORT = '5174';
const E2E_CONFIG_PATH = path.join(os.tmpdir(), 'cqvcs-e2e-config.yaml');

export default defineConfig({
  testDir: './e2e',
  fullyParallel: false,
  workers: 1,
  retries: process.env.CI ? 1 : 0,
  timeout: 60_000,
  expect: {
    timeout: 15_000,
  },
  reporter: 'list',
  use: {
    baseURL: `http://127.0.0.1:${FRONTEND_PORT}`,
    channel: 'chrome',
    headless: true,
    viewport: { width: 1440, height: 900 },
    trace: 'retain-on-failure',
  },
  webServer: [
    {
      command: `cargo run --no-default-features --bin cqvcs --manifest-path src-tauri/Cargo.toml -- server --bind 127.0.0.1:${BACKEND_PORT} --insecure`,
      url: `http://127.0.0.1:${BACKEND_PORT}/api/v1/health`,
      timeout: 120_000,
      reuseExistingServer: !process.env.CI,
      env: {
        ...process.env,
        CARROTQUANT_VCS_CONFIG_PATH: E2E_CONFIG_PATH,
      },
    },
    {
      command: `bun run vite --port ${FRONTEND_PORT} --strictPort --host 127.0.0.1`,
      url: `http://127.0.0.1:${FRONTEND_PORT}`,
      timeout: 30_000,
      reuseExistingServer: !process.env.CI,
      env: {
        ...process.env,
        VCS_BACKEND_PORT: BACKEND_PORT,
        CARROTQUANT_VCS_CONFIG_PATH: E2E_CONFIG_PATH,
      },
    },
  ],
});
