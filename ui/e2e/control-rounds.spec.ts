// Tab goes round the open tab's controls only in Edit's sidebar; elsewhere it carries on through the page or the dialog (FR-KEY-07).
import type { Locator, Page } from '@playwright/test';
import { expect, LIBRARY, test } from './fixtures';
import { tab } from './tab';

const stops = (region: Locator) => region.locator('[data-ctl]:not([tabindex="-1"]):not(:disabled)');
const focusedIn = (page: Page, selector: string) =>
  page.evaluate((s) => !!document.activeElement?.closest(s), selector);

test('the roll page: Tab leaves Conversion for the rest of the page', async ({ page }) => {
  await page.keyboard.press('j'); // Portra
  await page.keyboard.press('Enter');
  const conversion = page.locator('[data-component="RollConversion"]');
  await page.keyboard.press('c');
  const controls = stops(conversion);
  await expect(controls.first()).toBeFocused();
  const n = await controls.count();
  for (let i = 1; i < n; i++) {
    await tab(page);
    await expect(controls.nth(i)).toBeFocused();
  }
  await tab(page);
  expect(await focusedIn(page, '[data-component="RollConversion"]')).toBe(false);
  await expect(page.locator('body')).not.toBeFocused();
});

test('Edit: Tab goes round the open tab’s controls, Lab’s step buttons too', async ({ page }) => {
  const ctl = (id: string) => page.locator(`[data-ctl="${id}"]`);
  await page.keyboard.press('o');
  await page.keyboard.press('z');
  await expect(page.locator('[data-component="EditSidebar"]')).toBeVisible();
  // Edit's Tab is Halid's own, so plain Tab in WebKit too.
  await page.keyboard.press('Tab');
  await expect(ctl('lab.density.increase')).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(ctl('lab.density.decrease')).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await page.keyboard.press('Shift+Tab');
  await expect(ctl('saveRecipe')).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(ctl('lab.density.increase')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.locator('body')).toBeFocused();
  await expect(page.locator('[data-screen-label="Edit frame"]')).toBeVisible();
  await page.keyboard.press('Digit3');
  await page.keyboard.press('Tab');
  await expect(ctl('levels')).toBeFocused();
});

test.describe('dialogs', () => {
  // Radix's focus trap ignores WebKit's ⌥Tab (e2e/tab.ts): only Chrome's Tab is the app's here.
  test.skip(({ browserName }) => browserName !== 'chromium', 'Tab in a dialog is only the app’s in Chrome');

  test('Export’s settings: Tab goes on past the last one', async ({ page }) => {
    await page.keyboard.press('Control+KeyE');
    await page.keyboard.press('s');
    const settings = page.locator('[data-screen-label="Export dialog"] [data-component="DetailControls"]');
    await stops(settings).last().focus();
    await page.keyboard.press('Tab');
    expect(await focusedIn(page, '[data-screen-label="Export dialog"] [data-component="DetailControls"]')).toBe(false);
    expect(await focusedIn(page, '[data-screen-label="Export dialog"]')).toBe(true);
  });

  test.describe('Welcome', () => {
    test.use({ start: { ...LIBRARY, url: '/?fresh', shows: '[data-component="WelcomeDialog"]' } });

    test('Tab goes on past the correction keys', async ({ page }) => {
      const keys = page.locator('[data-component="WelcomeDialog"] [data-component="DetailControls"]');
      await stops(keys).last().focus();
      await page.keyboard.press('Tab');
      expect(await focusedIn(page, '[data-component="WelcomeDialog"] [data-component="DetailControls"]')).toBe(false);
      expect(await focusedIn(page, '[data-component="WelcomeDialog"]')).toBe(true);
    });
  });

  test('Preferences: Tab goes round the dialog, Close included, both ways', async ({ page }) => {
    await page.keyboard.press('Control+Comma');
    const sheet = page.locator('[data-component="PreferencesSheet"]');
    const prefs = stops(sheet);
    const close = sheet.getByRole('button', { name: /Close/ });
    await expect(prefs.first()).toBeFocused();
    await page.keyboard.press('Shift+Tab');
    await expect(close).toBeFocused();
    await page.keyboard.press('Shift+Tab');
    await expect(prefs.last()).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(close).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(prefs.first()).toBeFocused();
  });
});
