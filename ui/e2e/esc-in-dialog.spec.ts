// Esc works from the inside out (SPEC §7.4): in a dialog, it lets go of a control reached with Tab before it closes.
import { expect, test } from './fixtures';
import { tab } from './tab';

test('Preferences: Esc lets go of a control reached with Tab, a second Esc closes', async ({ page }) => {
  await page.keyboard.press('Control+Comma');
  const sheet = page.locator('[data-component="PreferencesSheet"]');
  await expect(sheet.locator('[data-ctl="theme"]')).toBeFocused();
  await tab(page);
  await expect(sheet.locator('[data-ctl="uiScale"]')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(sheet).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(sheet).toBeHidden();
});

test('Preferences: Esc where its focus starts closes it at once', async ({ page }) => {
  await page.keyboard.press('Control+Comma');
  const sheet = page.locator('[data-component="PreferencesSheet"]');
  await expect(sheet.locator('[data-ctl="theme"]')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(sheet).toBeHidden();
});
