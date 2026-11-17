// The shortcut sheet (`?`, FR-KEY-03) keeps each key whole (#330): a chord's
// caps never break across lines, nor reach into the action beside them. In
// every place the sheet opens, with macOS's key names and the others', at
// 1440×900 and the smallest page the layout is made for (960×500: a
// 1920×1080 screen at 200%, as display.spec.ts has it), in both themes; and
// with a key remapped longer than the keys' column.
import { expect, test, type Page } from '@playwright/test';

let errors: string[] = [];

test.beforeEach(async ({ page }) => {
  errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await page.route('https://picsum.photos/**', (r) =>
    r.fulfill({ contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" width="3" height="2"/>' }),
  );
});

test.afterEach(() => expect(errors).toEqual([]));

const press = async (page: Page, ...keys: string[]) => {
  for (const k of keys) await page.keyboard.press(k);
};

/** Preferences' Keys, from the palette. */
const openKeys = async (page: Page) => {
  await press(page, 'Shift+Semicolon');
  await page.keyboard.type('change keys');
  await press(page, 'Enter');
  await expect(page.locator('[data-component="KeymapDialog"]')).toBeVisible();
};

/** Each place the sheet opens, from the library; a mode's sheet is crop mode's, the corners' and the samplers' alike. */
const PLACES: [string, (page: Page) => Promise<void>][] = [
  ['the library', async () => {}],
  ['the sleeve page', (page) => press(page, 'Space')],
  ['the roll page', (page) => press(page, 'KeyJ', 'Enter')],
  ['the import', (page) => press(page, 'Control+KeyI')],
  ['Review', (page) => press(page, 'KeyO')],
  ['Edit', (page) => press(page, 'KeyO', 'KeyZ')],
  ['crop mode', (page) => press(page, 'KeyO', 'KeyZ', 'KeyC')],
  ['the export dialog', (page) => press(page, 'KeyO', 'Control+KeyE')],
  ['the export queue', (page) => press(page, 'Control+KeyJ')],
  ['Preferences', (page) => press(page, 'Control+Comma')],
  ['Keys', openKeys],
  ['Help', (page) => press(page, 'F1')],
];

const PLATFORMS = [
  [
    'macOS',
    'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36',
  ],
  [
    'Windows',
    'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36',
  ],
] as const;

const SIZES = [
  { width: 1440, height: 900 },
  { width: 960, height: 500 },
];

/**
 * The open sheet's keys, and those broken, as "GROUP · action: caps": a key
 * whose caps don't sit on one line, or that reaches into its row's action;
 * and a row with a line of keys that ends on a modifier, which a chord split
 * at the line's end leaves behind ("Ctrl Z Ctrl" over "⇧ Z").
 */
const keysOnSheet = (page: Page) =>
  page.evaluate(() => {
    const MODIFIERS = new Set(['Ctrl', 'Alt', '⇧', '⌘', '⌥', '⌃']);
    const broken: string[] = [];
    const name = (el: Element, action: Element) =>
      `${el.closest('[data-group]')!.getAttribute('data-group')} · ${action.textContent}: ${el.textContent}`;
    const keys = [...document.querySelectorAll('[data-component="ShortcutSheet"] [data-part="key"]')];
    for (const key of keys) {
      const action = key.parentElement!.nextElementSibling!;
      const caps = [...key.children].map((c) => c.getBoundingClientRect());
      const oneLine = Math.max(...caps.map((r) => r.top)) < Math.min(...caps.map((r) => r.bottom));
      const clear = key.getBoundingClientRect().right <= action.getBoundingClientRect().left;
      if (!oneLine || !clear) broken.push(name(key, action));
    }
    for (const row of new Set(keys.map((k) => k.parentElement!))) {
      const caps = [...row.querySelectorAll('[data-part="key"] > *')].filter((c) => c.textContent !== '/');
      const lines = new Map<number, string>();
      for (const c of caps) lines.set(Math.round(c.getBoundingClientRect().bottom), c.textContent!);
      const ends = [...lines.entries()].sort(([a], [b]) => a - b).map(([, last]) => last);
      if (ends.slice(0, -1).some((last) => MODIFIERS.has(last))) broken.push(name(row, row.nextElementSibling!));
    }
    return { count: keys.length, broken };
  });

const sheet = (page: Page) => page.locator('[data-component="ShortcutSheet"]');

const openLibrary = async (page: Page) => {
  await page.goto('/');
  await expect(page.getByText('CineStill 400D · Sep 2026').first()).toBeVisible();
};

for (const [platform, userAgent] of PLATFORMS)
  test.describe(`${platform}’s key names`, () => {
    test.use({ userAgent });

    test('undo and redo are two keys, each whole (#330)', async ({ page }) => {
      await openLibrary(page);
      await press(page, 'Shift+Slash');
      const undo = sheet(page)
        .locator('[data-group="GO"] > div')
        .filter({ hasText: /Undo \/ redo$/ })
        .locator('[data-part="key"]');
      await expect(undo).toHaveText(platform === 'macOS' ? ['⌘Z/', '⌘⇧Z'] : ['CtrlZ/', 'Ctrl⇧Z']);
    });

    for (const [place, go] of PLACES)
      test(`no key breaks across lines in ${place}, at either size, in either theme (#330)`, async ({ page }) => {
        await openLibrary(page);
        await go(page);
        await press(page, 'Shift+Slash');
        await expect(sheet(page)).toBeVisible();
        for (const size of SIZES) {
          await page.setViewportSize(size);
          for (const high of [false, true]) {
            await page.evaluate((high) => {
              if (high) document.documentElement.dataset.contrast = 'high';
              else delete document.documentElement.dataset.contrast;
            }, high);
            const keys = await keysOnSheet(page);
            expect(keys.count).toBeGreaterThan(100);
            expect(keys.broken, `${size.width}×${size.height}${high ? ', high contrast' : ''}`).toEqual([]);
          }
        }
      });

    test('a key remapped longer than the keys’ column widens it, and stays whole (#330)', async ({ page }) => {
      await openLibrary(page);
      await openKeys(page);
      const keys = page.locator('[data-component="KeymapDialog"]');
      await press(page, 'Slash');
      await expect(page.locator('#keymap-search')).toBeFocused();
      await page.keyboard.type('redo on this frame');
      await press(page, 'Enter');
      await expect(keys.locator('[data-part="capturing"]')).toBeVisible();
      // "Ctrl Alt ⇧ Num Enter", or "⌘ ⌥ ⇧ Num Enter": wider than the column's 112 px either way.
      await press(page, 'Control+Alt+Shift+NumpadEnter');
      await expect(keys.locator('[data-component="KeyRow"][aria-current="true"]')).toContainText('Num Enter');
      await press(page, 'Escape', 'Escape', 'Escape');
      await expect(keys).toBeHidden();
      await press(page, 'Shift+Slash');
      const go = sheet(page).locator('[data-part="others"] [data-group="GO"]');
      await expect(go).toContainText('Num Enter');
      const actionAt = (text: string) =>
        go
          .locator(':scope > div')
          .filter({ hasText: text })
          .locator('.whitespace-pre-wrap')
          .evaluate(
            (action) =>
              action.getBoundingClientRect().left - action.closest('[data-group]')!.getBoundingClientRect().left,
          );
      // The group's actions still line up, past the long chord: the column is wider than its 112 px and the gap.
      expect(await actionAt('Library')).toBeGreaterThan(112 + 12);
      expect(await actionAt('Undo / redo')).toBe(await actionAt('Library'));
      for (const size of SIZES) {
        await page.setViewportSize(size);
        expect((await keysOnSheet(page)).broken).toEqual([]);
      }
    });
  });
