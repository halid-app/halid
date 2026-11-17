// NFR-ACC-01 in the browser build: every control Tab reaches shows where
// the focus is, in both themes; and every page fits the smallest window the
// layout is made for, a 1920×1080 screen at 200% (960×500), and 1366×768 at
// 100%, with nothing cut part-way: Help's pages and the welcome included.
import { expect, test, type Page } from '@playwright/test';
import { tab } from './tab';

let errors: string[] = [];

test.beforeEach(async ({ page }) => {
  errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  // React's warnings too: a row key two rows share, say.
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await page.route('https://picsum.photos/**', (r) =>
    r.fulfill({ contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" width="3" height="2"/>' }),
  );
  await page.goto('/');
  await expect(page.getByText('CineStill 400D · Sep 2026').first()).toBeVisible();
});

// No runtime errors or console errors in any test.
test.afterEach(() => expect(errors).toEqual([]));

const blur = (page: Page) => page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
const highContrast = (page: Page) => page.evaluate(() => (document.documentElement.dataset.contrast = 'high'));

/**
 * How the focused element shows its focus: a ring at least `width` wide,
 * an accent border (its own or its field's), or accent text; null if it doesn't.
 */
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
    await page.keyboard.press('Escape');
    // Review, then Edit's sidebar, its controls on each tab.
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
      // Out of sight whole (a hint that didn't fit) is fine; so is a photo larger than its view, and crop mode's
      // handles, which sit across the frame's edge.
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

test('the welcome of a first start fits, at both sizes, and shows the focus', async ({ page }) => {
  await page.goto('/?fresh');
  await expect(page.locator('[data-component="WelcomeDialog"]')).toBeVisible();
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
