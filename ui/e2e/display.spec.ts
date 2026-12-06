// NFR-ACC-01: every control Tab reaches shows its focus, and every page fits the smallest window.
import type { Page } from '@playwright/test';
import { expect, LIBRARY, test } from './fixtures';
import { tab } from './tab';

const blur = (page: Page) => page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
const highContrast = (page: Page) => page.evaluate(() => (document.documentElement.dataset.contrast = 'high'));

/** A ring at least `width` wide, an accent border (its own or its field's), or accent text. */
const focusShown = (page: Page, width: number) =>
  page.evaluate((width) => {
    const el = document.activeElement;
    if (!(el instanceof HTMLElement) || el === document.body) return 'body';
    const probe = document.createElement('span');
    probe.style.color = 'var(--color-accent)';
    document.body.append(probe);
    const accent = getComputedStyle(probe).color;
    probe.remove();
    const s = getComputedStyle(el);
    const field = el.closest('label');
    const shown =
      (s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) >= width && s.outlineColor === accent) ||
      s.borderTopColor === accent ||
      (field && getComputedStyle(field).borderTopColor === accent) ||
      s.color === accent;
    return shown
      ? null
      : `${el.tagName.toLowerCase()} ${el.getAttribute('data-ctl') ?? el.textContent?.trim().slice(0, 30)}`;
  }, width);

/** Tab `times` from where the focus is, and say which stops showed no focus. */
async function tabThrough(page: Page, times: number, width: number) {
  const unseen: string[] = [];
  for (let i = 0; i < times; i++) {
    await tab(page);
    const shown = await focusShown(page, width);
    if (shown && shown !== 'body') unseen.push(shown);
  }
  return [...new Set(unseen)];
}

for (const theme of ['standard', 'high'] as const) {
  test(`every stop Tab reaches shows the focus (${theme})`, async ({ page }) => {
    const width = theme === 'high' ? 2 : 1;
    if (theme === 'high') await highContrast(page);
    // The library's bar and filters.
    expect(await tabThrough(page, 25, width)).toEqual([]);
    // Preferences.
    await page.keyboard.press('Control+Comma');
    expect(await tabThrough(page, 30, width)).toEqual([]);
    // Esc would let go of a control first (§7.4).
    await blur(page);
    await page.keyboard.press('Escape');
    // Review, then Edit's sidebar, its controls on each tab: of the first roll, as Tab selected the roll it stopped on.
    await blur(page);
    await page.keyboard.press('g');
    await page.keyboard.press('g');
    await page.keyboard.press('o');
    expect(await tabThrough(page, 20, width)).toEqual([]);
    await blur(page);
    await page.keyboard.press('z');
    await expect(page.locator('[data-component="EditSidebar"]')).toBeVisible();
    for (const tab of ['Digit1', 'Digit3', 'Digit4']) {
      await blur(page);
      await page.keyboard.press(tab);
      expect(await tabThrough(page, 12, width)).toEqual([]);
    }
    // The export dialog, its settings open.
    await blur(page);
    await page.keyboard.press('Control+KeyE');
    await page.keyboard.press('KeyS');
    expect(await tabThrough(page, 20, width)).toEqual([]);
  });
}

test('an empty date field shows its focus on its box (#600)', async ({ page }) => {
  // The import's metadata step, a new roll's: its dates empty.
  await page.keyboard.press('Control+KeyI');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-component="FolderContents"] [data-component="Frame"]')).not.toHaveCount(0);
  await page.keyboard.press('KeyU');
  await page.keyboard.press('Backspace');
  const start = page.getByPlaceholder('Start date');
  await expect(start).toHaveValue('');
  await start.focus();
  const border = await start.evaluate((el) => {
    const probe = document.createElement('span');
    probe.style.color = 'var(--color-accent)';
    document.body.append(probe);
    const accent = getComputedStyle(probe).color;
    probe.remove();
    return getComputedStyle(el.parentElement!).borderTopColor === accent;
  });
  expect(border).toBe(true);
});

/** Elements cut part-way by the window or a box that clips them; a scroller's content is fine. */
const cut = (page: Page) =>
  page.evaluate(() => {
    const out: string[] = [];
    for (const el of document.querySelectorAll('[data-component], button, input, select, [role=option]')) {
      const r = el.getBoundingClientRect();
      if (!r.width || !r.height) continue;
      let [l, t, rr, b] = [r.left, r.top, r.right, r.bottom];
      let scrolled = false;
      for (let p = el.parentElement; p && p !== document.body; p = p.parentElement) {
        const s = getComputedStyle(p);
        if (/(auto|scroll)/.test(s.overflowX + s.overflowY)) {
          scrolled = true;
          break;
        }
        if (/hidden|clip/.test(s.overflowX + s.overflowY)) {
          const q = p.getBoundingClientRect();
          [l, t, rr, b] = [Math.max(l, q.left), Math.max(t, q.top), Math.min(rr, q.right), Math.min(b, q.bottom)];
        }
      }
      if (scrolled) continue;
      [l, t, rr, b] = [Math.max(l, 0), Math.max(t, 0), Math.min(rr, innerWidth), Math.min(b, innerHeight)];
      // Out of sight whole is fine, as is a photo larger than its view, or a handle across an edge.
      if (rr - l <= 0.5 || b - t <= 0.5) continue;
      const name = el.getAttribute('data-component');
      if (name === 'Frame' || name === 'CropHandle') continue;
      if (l > r.left + 1 || t > r.top + 1 || rr < r.right - 1 || b < r.bottom - 1)
        out.push(`${name ?? el.tagName.toLowerCase()} ${(el.textContent ?? '').trim().slice(0, 24)}`);
    }
    return [...new Set(out)];
  });

for (const [name, size] of [
  ['1920×1080 at 200%', { width: 960, height: 500 }],
  ['1366×768 at 100%', { width: 1366, height: 689 }],
] as const) {
  test(`every page fits ${name}`, async ({ page }) => {
    await page.setViewportSize(size);
    const pages: [string, () => Promise<unknown>][] = [
      ['the library', async () => {}],
      ['the roll page', () => page.keyboard.press('Enter')],
      ['Review', () => page.keyboard.press('Enter')],
      ['Edit', () => page.keyboard.press('KeyZ')],
      ['crop mode', () => page.keyboard.press('KeyC')],
      ['the corners', () => page.keyboard.press('Escape').then(() => page.keyboard.press('Digit4'))],
      ['the export dialog', () => page.keyboard.press('Control+KeyE')],
      ['its settings', () => page.keyboard.press('KeyS')],
      ['Preferences', () => page.keyboard.press('Escape').then(() => page.keyboard.press('Control+Comma'))],
      ['the shortcut sheet', () => page.keyboard.press('Escape').then(() => page.keyboard.press('Shift+Slash'))],
      ['the import', () => page.keyboard.press('Escape').then(() => page.keyboard.press('Control+KeyI'))],
      ['Help', () => page.keyboard.press('F1')],
      ['the flat-field guide', () => page.keyboard.press('Enter')],
      [
        'the licences',
        async () => {
          await page.keyboard.press('Escape');
          for (let i = 0; i < 5; i++) await page.keyboard.press('ArrowDown');
          await page.keyboard.press('Enter');
        },
      ],
    ];
    for (const [where, go] of pages) {
      await go();
      await page.waitForTimeout(150);
      expect(await cut(page), where).toEqual([]);
    }
  });
}

test('a footer short of room drops its hints from the end, whole (#589)', async ({ page }) => {
  await page.setViewportSize({ width: 960, height: 500 });
  // A roll's export under way: the queue's hints for it run past its width.
  for (const k of ['Enter', 'Enter', 'Control+KeyE', 'Enter', 'Control+KeyJ']) await page.keyboard.press(k);
  const shown = await page
    .locator('[data-component="ExportQueue"] [data-component="HintText"] > div')
    .evaluate((line) => {
      const box = line.getBoundingClientRect();
      return [...line.children].map((h) => {
        const r = h.getBoundingClientRect();
        if (r.top >= box.bottom) return 'gone';
        return r.right <= box.right + 0.5 ? 'whole' : 'cut';
      });
    });
  expect(shown).toContain('gone');
  expect(shown.join(' ')).toMatch(/^(whole )+(gone ?)+$/);
});

test('the roll page at 960×500 keeps the variant j k select in sight', async ({ page }) => {
  await page.setViewportSize({ width: 960, height: 500 });
  await page.keyboard.press('KeyJ'); // Portra: Scan 2 (neutral, warm), Scan 1 (default)
  await page.keyboard.press('Enter');
  const selected = page.locator('[data-component="ScanList"] [aria-current="true"]');
  for (const [key, name] of [
    ['KeyJ', 'warm'],
    ['KeyJ', 'default'],
    ['KeyK', 'warm'],
    ['KeyK', 'neutral'],
  ]) {
    await page.keyboard.press(key);
    await expect(selected).toContainText(name);
    await expect(selected).toBeInViewport({ ratio: 1 });
  }
});

test('the date picker at 960×500 opens whole, and its keys bring it back in sight (#699)', async ({ page }) => {
  await page.setViewportSize({ width: 960, height: 500 });
  await page.keyboard.press('KeyJ');
  await page.keyboard.press('Enter'); // Portra's roll page, shot from 12 Aug 2026
  await page.locator('#roll-from').click();
  // Its last line: WebKit scrolls by whole pixels, so the box's own edge may stay a fraction of one cut.
  const footer = page.locator('[data-component="DatePicker"]').getByRole('button', { name: 'Clear' });
  await expect(footer).toBeInViewport({ ratio: 1 });
  // The column scrolled back by hand: the next key brings the calendar back.
  await page.mouse.move(200, 200);
  await page.mouse.wheel(0, -400);
  await expect(footer).not.toBeInViewport();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await expect(
    page.locator('[data-component="DatePicker"]').getByRole('button', { name: '26', exact: true }),
  ).toBeInViewport({ ratio: 1 });
  await expect(footer).toBeInViewport({ ratio: 1 });
});

test('the import’s date picker at 960×500, taller than its form, keeps the field and the cursor’s day in sight (#699)', async ({
  page,
}) => {
  await page.setViewportSize({ width: 960, height: 500 });
  await page.keyboard.press('Control+KeyI');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-component="FolderContents"] [data-component="Frame"]').first()).toBeVisible();
  await page.locator('#import-from').fill('12 Aug 2026');
  await page.locator('#import-to').click(); // the calendar opens on the start's month
  const field = page.locator('#import-to');
  const day = (n: number) =>
    page.locator('[data-component="DatePicker"]').getByRole('button', { name: String(n), exact: true });
  await expect(day(12)).toBeInViewport({ ratio: 1 });
  await expect(field).toBeInViewport({ ratio: 1 });
  // Its fifth week is below the form's edge: the cursor brings it in.
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await expect(day(26)).toBeInViewport({ ratio: 1 });
  // 26 Sep, in its month's fourth week: room for the field again.
  await page.keyboard.press('PageDown');
  await expect(page.locator('[data-component="DatePicker"]')).toContainText('September 2026');
  await expect(day(26)).toBeInViewport({ ratio: 1 });
  await expect(field).toBeInViewport({ ratio: 1 });
});

/** A bar whose content runs past its edge: its overflow hides what doesn't fit. */
const overflowing = (page: Page) =>
  page.evaluate(() =>
    [
      document.querySelector('[data-component="ScanHeader"]'),
      document.querySelector('[data-component="ReviewBar"]')?.firstElementChild,
    ]
      .filter((el): el is Element => !!el && el.scrollWidth > el.clientWidth + 1)
      .map((el) => el.closest('[data-component]')?.getAttribute('data-component')),
  );

test.describe(() => {
  // An archive roll of half-frames among them: the seventh.
  test.use({ start: { ...LIBRARY, url: '/?rolls=14' } });

  test('Review fits 960×500 busy: a note, a selection, an export, and twelve half-frames a strip', async ({ page }) => {
    await page.setViewportSize({ width: 960, height: 500 });
    // CineStill has no flat-field; a strip selected, and an export under way.
    await page.keyboard.press('Enter');
    await page.keyboard.press('Enter');
    await page.keyboard.press('Shift+ArrowDown');
    await page.keyboard.press('Control+KeyE');
    await page.keyboard.press('Enter');
    await expect(page.locator('[data-component="ReviewBar"]')).toContainText('7 SELECTED');
    await expect(page.locator('[data-component="ExportIndicator"]')).toContainText('EXPORTING');
    for (const layout of ['Overview', 'Strip', 'Single']) {
      await page.waitForTimeout(150);
      expect(await cut(page), layout).toEqual([]);
      expect(await overflowing(page), layout).toEqual([]);
      await page.keyboard.press('KeyV');
    }
    await page.keyboard.press('Control+KeyL');
    for (let i = 0; i < 6; i++) await page.keyboard.press('KeyJ');
    await page.keyboard.press('Enter');
    await page.keyboard.press('Enter');
    await expect(page.locator('[data-strip-row="0"] [data-component="Frame"]')).toHaveCount(12);
    await page.waitForTimeout(150);
    expect(await cut(page)).toEqual([]);
    const sideways = await page.locator('[data-scroller="review"]').evaluate((el) => el.scrollWidth - el.clientWidth);
    expect(sideways).toBe(0);
  });
});

test.describe(() => {
  test.use({ start: { ...LIBRARY, url: '/?fresh', shows: '[data-component="WelcomeDialog"]' } });

  test('the welcome of a first start fits, at both sizes, and shows the focus', async ({ page }) => {
    for (const size of [
      { width: 960, height: 500 },
      { width: 1366, height: 689 },
    ]) {
      await page.setViewportSize(size);
      await page.waitForTimeout(150);
      expect(await cut(page)).toEqual([]);
    }
    expect(await tabThrough(page, 8, 1)).toEqual([]);
  });
});

test.describe('the UI scale from the palette', () => {
  const status = (page: Page) => page.locator('[data-component="StatusLine"]');
  const palette = async (page: Page, words: string) => {
    await page.keyboard.press('Shift+Semicolon');
    await page.keyboard.type(words);
    await page.keyboard.press('Enter');
  };

  test('steps it on the library and in Edit, and Preferences shows it', async ({ page }) => {
    await palette(page, 'bigger');
    await expect(status(page)).toHaveText(/^UI scale 125% · 100% in Preferences/);
    await page.keyboard.press('KeyO');
    await page.keyboard.press('KeyZ');
    await expect(page.locator('[data-component="EditSidebar"]')).toBeVisible();
    await palette(page, 'bigger');
    await expect(status(page)).toHaveText(/^UI scale 150% · 100% in Preferences/);
    await page.keyboard.press('Control+Comma');
    await expect(page.locator('[data-ctl="uiScale"] [aria-pressed="true"]')).toHaveText('150%');
    await page.keyboard.press('Escape');
    await palette(page, 'interface back');
    await expect(status(page)).toHaveText(/^UI scale 100% · in Preferences /);
  });
});
