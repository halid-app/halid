// SPEC FR-KEY-10: Tab is for the view's inputs, and a page opens with focus in its view.
import type { Locator, Page } from '@playwright/test';
import { expect, test } from './fixtures';
import { shiftTab, tab } from './tab';

/** Clicked, never Tab stops: their actions have keys. */
const NOT_STOPS = ['PageHeader', 'TopBar', 'ScanHeader', 'Stepper', 'KeyHintLine']
  .map((c) => `[data-component="${c}"] button`)
  .join(', ');

const headerStops = (page: Page) =>
  page
    .locator(NOT_STOPS)
    .evaluateAll((els) => els.filter((el) => (el as HTMLElement).tabIndex >= 0).map((el) => el.textContent));

const view = (page: Page) => page.locator('[data-part="view-start"]');

test('each page opens with focus in its view, and Tab skips its header and key-hint line', async ({ page }) => {
  // The library: its rolls first; its header's inputs, Sort and the search, are still stops.
  await expect(view(page)).toBeFocused();
  expect(await headerStops(page)).toEqual([]);
  await tab(page);
  await expect(page.getByRole('button', { name: 'CineStill 400D · Sep 2026' })).toBeFocused();
  await tab(page);
  await expect(page.getByRole('button', { name: 'Portra 400 · Aug 2026' })).toBeFocused();
  await shiftTab(page);
  await shiftTab(page);
  await expect(page.locator('#lib-search')).toBeFocused();
  await shiftTab(page);
  await expect(page.getByRole('combobox', { name: 'Sort' })).toBeFocused();
  await page.keyboard.press('Escape');

  // The roll page: its conversion's first control, not the header's Library, Export and Open.
  await page.keyboard.press('j');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-screen-label="Roll page"]')).toBeVisible();
  await expect(view(page)).toBeFocused();
  expect(await headerStops(page)).toEqual([]);
  await tab(page);
  await expect(page.locator('[data-component="RollConversion"] [data-ctl]').first()).toBeFocused();
  await page.keyboard.press('Escape');

  // Review has no inputs: its Export button is the one stop.
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-component="ScanHeader"]')).toBeVisible();
  await expect(view(page)).toBeFocused();
  expect(await headerStops(page)).toEqual([]);
  await tab(page);
  await expect(page.locator('[data-component="ReviewBar"]').getByRole('button', { name: /Export/ })).toBeFocused();

  // The import: the step's own button, not the header's Library or the step rail.
  await page.keyboard.press('Control+KeyI');
  await expect(page.locator('[data-screen-label="Import"]')).toBeVisible();
  await expect(view(page)).toBeFocused();
  expect(await headerStops(page)).toEqual([]);
  await tab(page);
  await expect(page.getByRole('button', { name: 'Choose folder…' })).toBeFocused();
});

/** One stop: its options aren't stops, ↑ / ↓ move its choice (↑ to the next, stopping at the ends), and Tab leaves it (#649). */
async function oneStop(page: Page, group: Locator, { tabOut = true } = {}) {
  const options = group.locator('button');
  expect(await options.evaluateAll((bs) => bs.map((b) => (b as HTMLElement).tabIndex))).not.toContain(0);
  await group.focus();
  const pressed = group.locator('[aria-pressed="true"]');
  const was = await pressed.textContent();
  const last = await options.last().getAttribute('aria-pressed');
  await page.keyboard.press(last === 'true' ? 'ArrowDown' : 'ArrowUp');
  await expect(pressed).not.toHaveText(was!);
  await expect(group).toBeFocused();
  if (!tabOut) return;
  await tab(page);
  expect(await group.evaluate((g) => g.contains(document.activeElement))).toBe(false);
}

test('a choice among a view’s inputs is one Tab stop, and ↑ ↓ move it (#649)', async ({ page }) => {
  // The library's filters, under its header: one stop each.
  await page.keyboard.press('KeyF');
  const filters = page.locator('[data-component="FilterBar"]');
  await page.locator('#lib-search').focus();
  await tab(page);
  await expect(filters.getByRole('group', { name: 'Process' })).toBeFocused();
  await tab(page);
  await expect(filters.getByRole('group', { name: 'Format' })).toBeFocused();
  await oneStop(page, filters.getByRole('group', { name: 'Status' }));
  await page.keyboard.press('Escape');
  await page.locator('[data-component="FilterBar"]').getByRole('button', { name: /Clear/ }).click();

  // The roll page's Shot on, and a custom stock's Process.
  await page.keyboard.press('j');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-screen-label="Roll page"]')).toBeVisible();
  await oneStop(page, page.getByRole('group', { name: 'Shot on' }));
  await page.getByPlaceholder('Search film stocks…').click();
  await page.keyboard.type('Zz');
  await page.getByText('+ Add custom stock').dispatchEvent('mousedown');
  await expect(page.getByRole('textbox', { name: 'Name' })).toBeFocused();
  await tab(page);
  const process = page.getByRole('form', { name: 'New custom stock' }).getByRole('group', { name: 'Process' });
  await expect(process).toBeFocused();
  await oneStop(page, process);
  await expect(page.getByRole('textbox', { name: 'ISO' })).toBeFocused();
});

test('the setup library’s Mirrored is one Tab stop (#649)', async ({ page, browserName }) => {
  await page.keyboard.press('Shift+Semicolon');
  await page.keyboard.type('scan-setup');
  await page.keyboard.press('Enter');
  const mirrored = page.getByRole('group', { name: 'Mirrored' });
  // WebKit's ⌥Tab doesn't move focus in a dialog (tab.ts).
  await oneStop(page, mirrored, { tabOut: browserName === 'chromium' });
  await expect(mirrored.locator('[aria-pressed="true"]')).toHaveText('Yes');
});
