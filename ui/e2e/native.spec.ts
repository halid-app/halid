// NFR-PLAT-02 in the browser build: an app, not a web page. Nothing is
// selected by a drag, a double- or triple-click or Select All, images don't
// drag, and a right-click opens no menu; text fields, and text worth
// copying, still select and keep the menu.
import { expect, test, type Page } from '@playwright/test';

const selection = (page: Page) => page.evaluate(() => document.getSelection()?.toString() ?? '');

/** A press at (x, y), dragged by (dx, dy). */
async function drag(page: Page, [x, y]: [number, number], [dx, dy]: [number, number]) {
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + dx, y + dy, { steps: 10 });
  await page.mouse.up();
}

/** Every way a page selects text but a field's: a drag across it, a triple-click, Select All. */
async function expectNothingSelected(page: Page, text: string) {
  await drag(page, [12, 12], [1000, 700]);
  expect(await selection(page)).toBe('');
  await page.getByText(text).first().click({ clickCount: 3 });
  expect(await selection(page)).toBe('');
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press('ControlOrMeta+KeyA');
  expect(await selection(page)).toBe('');
}

let errors: string[] = [];

test.beforeEach(async ({ page }) => {
  errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  // The mock's stock photos come over the network: blank ones here, so nothing waits on it.
  await page.route('https://picsum.photos/**', (r) =>
    r.fulfill({ contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" width="3" height="2"/>' }),
  );
  await page.goto('/');
  await expect(page.getByText('CineStill 400D · Sep 2026').first()).toBeVisible();
});

test.afterEach(() => expect(errors).toEqual([]));

test('a drag, a double- or triple-click, or Select All selects nothing', async ({ page }) => {
  await expectNothingSelected(page, '6 rolls · 168 frames');
  // A double-click on a roll opens it, and leaves nothing selected on its page.
  await page.getByText('CineStill 400D · Sep 2026').first().dblclick();
  await expect(page.locator('[data-screen-label="Roll page"]')).toBeVisible();
  expect(await selection(page)).toBe('');
  await expectNothingSelected(page, 'Name');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-component="ScanHeader"]')).toBeVisible();
  await expectNothingSelected(page, '14/36 accepted');
});

test('an image doesn’t drag', async ({ page }) => {
  await page.evaluate(() => {
    (window as { drags?: number }).drags = 0;
    window.addEventListener('dragstart', () => (window as { drags?: number }).drags!++, true);
  });
  const box = (await page.locator('[data-component="Frame"] img').first().boundingBox())!;
  await drag(page, [box.x + box.width / 2, box.y + box.height / 2], [120, 120]);
  expect(await page.evaluate(() => (window as { drags?: number }).drags)).toBe(0);
});

test('a text field keeps its caret and selection', async ({ page }) => {
  await page.keyboard.press('Slash');
  const search = page.locator('[data-component="TopBar"] input');
  await expect(search).toBeFocused();
  await page.keyboard.type('portra 400');
  const range = () => search.evaluate((el: HTMLInputElement) => [el.selectionStart, el.selectionEnd]);
  await page.keyboard.press('ControlOrMeta+KeyA');
  expect(await range()).toEqual([0, 10]);
  await search.dblclick({ position: { x: 20, y: 10 } });
  expect(await range()).toEqual([0, 6]);
  const box = (await search.boundingBox())!;
  await page.keyboard.press('End');
  await drag(page, [box.x + 4, box.y + box.height / 2], [box.width - 8, 0]);
  expect(await range()).toEqual([0, 10]);
  await page.keyboard.type('hp5');
  await expect(search).toHaveValue('hp5');
});

test('a path can be selected, to copy it', async ({ page }) => {
  await page.keyboard.press('Shift+Semicolon');
  await page.keyboard.type('remove cinestill');
  await page.keyboard.press('Enter');
  const path = page.locator('[data-component="CopyableText"]');
  await expect(path).toHaveText(/cinestill/);
  await path.click({ clickCount: 3 });
  expect((await selection(page)).trim()).toBe(await path.textContent());
});

test('a right-click opens the webview’s menu only in a text field or over a path', async ({ page }) => {
  // After the app's own listener: whether the webview would show its menu.
  await page.evaluate(() => {
    const w = window as { menus?: boolean[] };
    w.menus = [];
    window.addEventListener('contextmenu', (e) => w.menus!.push(!e.defaultPrevented));
  });
  const menus = () => page.evaluate(() => (window as { menus?: boolean[] }).menus);
  await page.getByText('6 rolls · 168 frames').click({ button: 'right' });
  await page.locator('[data-component="Frame"] img').first().click({ button: 'right' });
  await page.keyboard.press('Slash');
  await page.locator('[data-component="TopBar"] input').click({ button: 'right' });
  await page.keyboard.press('Escape');
  await page.keyboard.press('Shift+Semicolon');
  await page.keyboard.type('remove cinestill');
  await page.keyboard.press('Enter');
  await page.locator('[data-component="CopyableText"]').click({ button: 'right' });
  expect(await menus()).toEqual([false, false, true, true]);
});
