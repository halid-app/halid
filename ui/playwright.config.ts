import { defineConfig } from '@playwright/test';
import { devPort } from './vite.config';

const ci = !!process.env.CI;
const url = `http://127.0.0.1:${devPort}`;

export default defineConfig({
  testDir: 'e2e',
  fullyParallel: true,
  // A stray `test.only` must not pass CI by skipping the rest.
  forbidOnly: ci,
  reporter: ci ? [['github'], ['html', { open: 'never' }]] : 'list',
  use: {
    baseURL: url,
    viewport: { width: 1440, height: 900 },
  },
  // The app runs in WebView2 on Windows (Chromium), and in WebKit on macOS and Linux.
  projects: [
    // The system Chrome: no separate browser download.
    { name: 'chrome', use: { channel: 'chrome' } },
    // Playwright's own WebKit: `pnpm exec playwright install webkit` (`just setup` does).
    { name: 'webkit', use: { browserName: 'webkit' } },
  ],
  webServer: {
    command: 'pnpm run dev',
    url,
    // Reused only when HALID_UI_PORT names it: on the default port it may be another checkout's.
    reuseExistingServer: !!process.env.HALID_UI_PORT,
  },
});
