// A dialog's focus starts on its list or its text, and Tab goes round its stops from there (SPEC §7).
import type { Page } from '@playwright/test';
import { expect, test } from './fixtures';

const fromPalette = async (page: Page, words: string) => {
  await page.keyboard.press('Shift+Semicolon');
  await page.keyboard.type(words);
  await page.keyboard.press('Enter');
};

/** Each dialog whose focus starts on a list or a text that scrolls: its name, that element, and how it opens. */
const DIALOGS: [string, string, (page: Page) => Promise<void>][] = [
  ['Help', '#dlg-help', (page) => page.keyboard.press('F1')],
  ['the shortcut sheet', '#dlg-keys', (page) => page.keyboard.press('Shift+Slash')],
  ['the flat-field guide', '#dlg-guide', (page) => fromPalette(page, 'flat-field guide')],
  ['Licences', '#dlg-licences', (page) => fromPalette(page, 'licences')],
  ['What’s new', '#dlg-whats-new', (page) => fromPalette(page, 'what')],
  ['the sleeve page', '#sleeve-page', (page) => page.keyboard.press('Space')],
  ['Keys', '#dlg-keymap', (page) => fromPalette(page, 'change keys')],
  ['the export queue', '#dlg-queue', (page) => page.keyboard.press('Control+KeyJ')],
];

const inDialog = (page: Page) => page.evaluate(() => !!document.activeElement?.closest('[data-dlg]'));

for (const [name, start, open] of DIALOGS)
  test(`Tab moves on from where ${name}’s focus starts, and comes round to it again`, async ({ page, browserName }) => {
    test.skip(
      browserName === 'webkit',
      'Radix’s focus trap ignores ⌥Tab, the Tab that reaches buttons here (e2e/tab.ts)',
    );
    await open(page);
    const first = page.locator(start);
    await expect(first).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(first).not.toBeFocused();
    expect(await inDialog(page)).toBe(true);
    for (let i = 0; i < 12 && !(await first.evaluate((el) => el === document.activeElement)); i++) {
      await page.keyboard.press('Tab');
      expect(await inDialog(page)).toBe(true);
    }
    await expect(first).toBeFocused();
  });
