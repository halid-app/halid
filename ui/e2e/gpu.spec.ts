// GPU previews in a browser (FR-VIEW-05): the renderer's real shaders draw
// the core's self-test patches, C-41 and B&W, and the core (as
// WebAssembly) judges them against its own render. Software WebGL, so a
// machine without a GPU checks the same shaders.
import { expect, test } from '@playwright/test';

test.use({ launchOptions: { args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] } });

test('the GPU self-test passes at start-up, and Preferences says so', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto('/');
  await expect(page.getByText('CineStill 400D · Sep 2026').first()).toBeVisible();
  await page.keyboard.press('Control+Comma');
  const sheet = page.locator('[data-component="PreferencesSheet"]');
  await expect(sheet).toContainText(/GPU self-test\s*PASSED · .+ · \d+\.\d ms per preview/);
  // Again, on request: the same.
  await page.getByRole('button', { name: 'Run the self-test again' }).click();
  await expect(page.locator('[data-component="Toast"]')).toContainText(/GPU self-test passed · \d+\.\d ms per preview/);
  await page.keyboard.press('Escape');
  await page.keyboard.press('KeyO');
  await expect(page.locator('[data-component="CpuPreviewBadge"]')).toHaveCount(0);
  expect(errors).toEqual([]);
});
