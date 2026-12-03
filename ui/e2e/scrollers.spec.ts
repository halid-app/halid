// WebView2, as Chromium, makes a box that scrolls a Tab stop of its own; Halid's aren't (as the roll page's strip).
import type { Page } from '@playwright/test';
import { expect, test } from './fixtures';

/** The boxes Tab stopped on that Chromium made stops: neither a control nor given a tabindex. */
async function scrollerStops(page: Page, key: string, times: number) {
  const found = new Set<string>();
  for (let i = 0; i < times; i++) {
    await page.keyboard.press(key);
    const box = await page.evaluate(() => {
      const el = document.activeElement;
      if (!el || el === document.body || el.hasAttribute('tabindex')) return null;
      if (el.matches('button, input, select, textarea, a[href]')) return null;
      return el.closest('[data-component]')?.getAttribute('data-component') ?? el.tagName;
    });
    if (box) found.add(box);
  }
  return [...found];
}

// Small enough that the import's roll, the stock list and the sleeve all scroll.
test.use({ viewport: { width: 900, height: 560 } });

test.beforeEach(({ browserName }) => test.skip(browserName === 'webkit', 'WebKit makes no scroller a Tab stop'));

test('the import’s roll and the stock list aren’t Tab stops', async ({ page }) => {
  await page.keyboard.press('Control+KeyI');
  await page.keyboard.press('Enter'); // a folder: its roll, its stock
  await expect(page.locator('[data-component="FolderContents"]')).toBeVisible();
  expect(await scrollerStops(page, 'Tab', 30)).toEqual([]);
});

test('the sleeve’s scroll area isn’t a Tab stop', async ({ page }) => {
  await page.keyboard.press('Space');
  await expect(page.locator('#sleeve-page')).toBeFocused();
  expect(await scrollerStops(page, 'Shift+Tab', 6)).toEqual([]);
});
