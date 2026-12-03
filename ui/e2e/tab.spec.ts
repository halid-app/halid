// SPEC FR-KEY-10: Tab is for the view's inputs, and a page opens with focus in its view.
import type { Page } from '@playwright/test';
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
