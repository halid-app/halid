// GPU previews (FR-VIEW-05) on software WebGL, so a machine without a GPU checks the same shaders.
import { expect, test } from './fixtures';

test.use({ launchOptions: { args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] } });

test('the GPU self-test passes at start-up, and Preferences says so', async ({ page }) => {
  await page.keyboard.press('Control+Comma');
  const sheet = page.locator('[data-component="PreferencesSheet"]');
  await expect(sheet).toContainText(/GPU self-test\s*PASSED · .+ · \d+\.\d ms per preview/);
  await page.getByRole('button', { name: 'Run the self-test again' }).click();
  await expect(page.locator('[data-component="StatusLine"]')).toContainText(
    /GPU self-test passed · \d+\.\d ms per preview/,
  );
  await page.keyboard.press('Escape');
  await page.keyboard.press('KeyO');
  await expect(page.locator('[data-component="CpuPreviewBadge"]')).toHaveCount(0);
});
