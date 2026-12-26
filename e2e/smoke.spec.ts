import fs from 'fs';
import os from 'os';
import path from 'path';
import { execFileSync } from 'child_process';
import { test, expect } from '@playwright/test';

const binName = process.platform === 'win32' ? 'cqvcs.exe' : 'cqvcs';
const cqvcsBin = path.resolve(process.cwd(), 'src-tauri', 'target', 'debug', binName);

let workspaceDir = '';

test.describe('CarrotQuant VCS E2E smoke flow', () => {
  test.beforeAll(() => {
    workspaceDir = fs.mkdtempSync(path.join(os.tmpdir(), 'cqvcs-e2e-ws-'));
    execFileSync(cqvcsBin, ['init', workspaceDir, '-n', 'E2E_Smoke', '--metric-source', 'artifacts/metrics.yaml']);
    execFileSync(cqvcsBin, ['-C', workspaceDir, 'metric', 'add', 'sharpe', 'Sharpe']);
    execFileSync(cqvcsBin, ['-C', workspaceDir, 'new', '-s', 'Initial baseline', '-d', 'alpha']);
    const alphaDir = path.join(workspaceDir, 'alpha');
    fs.writeFileSync(path.join(alphaDir, 'strategy.py'), "def run():\n    return 'v1'\n", 'utf-8');
    fs.mkdirSync(path.join(alphaDir, 'artifacts'), { recursive: true });
    fs.writeFileSync(
      path.join(alphaDir, 'artifacts', 'metrics.yaml'),
      'sharpe: 1.85\nmax_drawdown: 0.12\n',
      'utf-8'
    );
  });

  test.afterAll(() => {
    if (workspaceDir && fs.existsSync(workspaceDir)) {
      fs.rmSync(workspaceDir, { recursive: true, force: true });
    }
  });

  test('open workspace, evolve, lock/unlock, diff, settings, delete and restore', async ({ page }) => {
    const consoleErrors: string[] = [];
    const pageErrors: string[] = [];
    const failedResponses: string[] = [];

    page.on('console', (msg) => {
      if (msg.type() === 'error') consoleErrors.push(msg.text());
    });
    page.on('pageerror', (err) => pageErrors.push(err.message));
    page.on('response', (res) => {
      if (res.status() >= 400) failedResponses.push(`${res.status()} ${res.url()}`);
    });

    // 1. 打开工作区并点击节点展开侧边栏
    await page.goto('/');
    await expect(page.getByRole('heading', { name: '打开工作区' })).toBeVisible();
    await page.getByPlaceholder('工作区绝对路径').fill(workspaceDir);
    await page.getByRole('button', { name: '打开' }).click();

    await expect(page.getByRole('heading', { name: 'Initial baseline' })).toBeVisible();
    await expect(page.getByText('1.85')).toBeVisible();
    await page.getByRole('heading', { name: 'Initial baseline' }).click();
    await expect(page.getByText('strategy.py')).toBeVisible();

    // 2. 派生新版本 v2 (beta)
    await page.getByRole('button', { name: '新建版本' }).first().click();
    const nameInput = page.getByPlaceholder('目录名', { exact: true });
    await expect(nameInput).toBeVisible();
    await nameInput.fill('beta');
    await page.getByPlaceholder('标题', { exact: true }).fill('Beta Iteration');
    await page.getByRole('button', { name: /创建版本/ }).click();
    await expect(nameInput).toBeHidden();

    await expect(page.getByRole('heading', { name: 'Beta Iteration' })).toBeVisible();
    await page.getByRole('heading', { name: 'Beta Iteration' }).click();
    await expect(page.getByText('v2').first()).toBeVisible();

    // 3. 锁定与解锁 v2（限定在侧边栏中操作）
    const sidebar = page.locator('aside');
    await sidebar.getByRole('button', { name: '锁定版本' }).click();
    await expect(sidebar.getByRole('button', { name: '解除锁定' })).toBeVisible();
    await sidebar.getByRole('button', { name: '解除锁定' }).click();
    await expect(sidebar.getByRole('button', { name: '锁定版本' })).toBeVisible();

    // 4. 打开并关闭 Diff 视图
    await sidebar.getByRole('button', { name: '比对差异' }).click();
    await expect(page.getByText('strategy.py').first()).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(sidebar).toBeVisible();

    // 5. 打开设置中心并切换 4 个标签页
    await page.getByRole('button', { name: '设置' }).click();
    await expect(page.getByText('设置中心')).toBeVisible();
    await page.getByRole('button', { name: '展示指标' }).click();
    await expect(page.getByText('指标文件路径')).toBeVisible();
    await page.getByRole('button', { name: '偏好设置' }).click();
    await expect(page.getByText('界面主题')).toBeVisible();
    await page.getByRole('button', { name: '危险区' }).click();
    await expect(page.getByText('危险操作区 (Danger Zone)')).toBeVisible();
    await page.getByRole('button', { name: '关闭', exact: true }).click();

    // 6. 删除 v2 -> 回收站还原 v2（限定在侧边栏并校验确认弹窗版本为 v2）
    await sidebar.getByRole('button', { name: '移入回收站' }).click();
    await expect(page.getByText(/确定要将版本.*v2/)).toBeVisible();
    await page.getByRole('button', { name: '确认删除' }).click();
    await expect(page.getByRole('heading', { name: 'Beta Iteration' })).toHaveCount(0);

    await page.getByRole('button', { name: '回收站', exact: true }).click();
    await expect(page.getByText('v2').first()).toBeVisible();
    await page.getByRole('button', { name: '还原' }).first().click();
    await expect(page.getByRole('heading', { name: 'Beta Iteration' })).toBeVisible();

    expect(pageErrors, `Unexpected page errors: ${pageErrors.join('; ')}`).toEqual([]);
    expect(consoleErrors, `Unexpected console errors: ${consoleErrors.join('; ')}`).toEqual([]);
    expect(failedResponses, `Unexpected HTTP >= 400: ${failedResponses.join('; ')}`).toEqual([]);
  });
});
