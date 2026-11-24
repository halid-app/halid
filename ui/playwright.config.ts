import { defineConfig } from '@playwright/test';
import { devPort } from './vite.config';

const ci = !!process.env.CI;
const url = `http://127.0.0.1:${devPort}`;

export default defineConfig({
  testDir: 'e2e',
  fullyParallel: true,
  // A stray `test.only` must not pass CI by skipping the rest.
  forbidOnly: ci,
  // In CI: failures annotated on the pull request, plus an HTML report the job uploads.
  reporter: ci ? [['github'], ['html', { open: 'never' }]] : 'list',
  use: {
    baseURL: url,
    viewport: { width: 1440, height: 900 },
  },
  // The app runs in WebView2 on Windows (Chromium), and in WebKit on macOS and Linux.
  projects: [
    // The system Chrome: no separate browser download.
    { name: 'chrome', use: { channel: 'chrome' } },
    // Playwright's own WebKit: `npx playwright install webkit` (`just setup` does).
    { name: 'webkit', use: { browserName: 'webkit' } },
  ],
  webServer: {
    command: 'npm run dev',
    url,
    // A server already on the port is reused only when HALID_UI_PORT names it. On the default
    // port it may be another checkout's, and the tests would pass or fail on that one's code.
    reuseExistingServer: !!process.env.HALID_UI_PORT,
  },
});
