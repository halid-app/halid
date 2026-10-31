// NFR-PERF-08 in the browser build: a library of 500 rolls draws only what's
// near the screen, in both views, however far it's scrolled, and keys bring
// the selection into view.
import { expect, test, type Page } from '@playwright/test';

/**
 * Frames in the DOM at any moment: a screen's worth and one either side,
 * whatever the library's size (17,048 frames here). Three rows of sleeve
 * pages of 72-frame half-frame rolls come close.
 */
const LIMIT = 1500;

const scroller = (page: Page) => page.locator('[data-scroller="lib"]');
const roll = (page: Page, i: number) => page.locator(`[data-roll-row="${i}"]`);
const selected = (page: Page) => page.locator('[data-roll-row][aria-current="true"]');
const frames = (page: Page) => page.locator('[data-component="Frame"]').count();
const nextFrame = (page: Page) =>
  page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));

let errors: string[] = [];

test.beforeEach(async ({ page }) => {
  errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  // The mock's stock photos come over the network: blank ones here, so nothing waits on it.
  await page.route('https://picsum.photos/**', (r) =>
    r.fulfill({ contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" width="3" height="2"/>' }),
  );
  await page.goto('/?rolls=500');
  // The mock reads every scan's files to start: slow on a CI runner, and not what's measured here.
  await expect(page.locator('[data-component="TopBar"]')).toContainText('500 rolls', { timeout: 60_000 });
});

test.afterEach(() => expect(errors).toEqual([]));

for (const view of ['strips', 'sleeves'] as const) {
  test(`scrolling through 500 rolls keeps a few screens in the DOM (${view})`, async ({ page }) => {
    if (view === 'sleeves') await page.keyboard.press('KeyV');
    const end = await scroller(page).evaluate((el) => el.scrollHeight - el.clientHeight);
    expect(end).toBeGreaterThan(50_000);
    let most = 0;
    for (let y = 0; y <= end + 1200; y += 1200) {
      await scroller(page).evaluate((el, top) => (el.scrollTop = top), y);
      await nextFrame(page);
      most = Math.max(most, await frames(page));
    }
    expect(most).toBeGreaterThan(0);
    expect(most).toBeLessThan(LIMIT);
    // At the end, the last roll is there.
    await expect(roll(page, 499)).toBeInViewport();
  });
}

test('a strip fades out at an edge it runs on past (FR-LIB-07)', async ({ page }) => {
  const edge = (side: string) => roll(page, 0).locator(`[data-part="${side}"]`);
  await expect(edge('after')).toBeVisible();
  await expect(edge('before')).toHaveCount(0);
  await page.keyboard.press('l');
  await expect(edge('before')).toBeVisible();
  for (let i = 0; i < 12; i++) await page.keyboard.press('l');
  await expect(edge('after')).toHaveCount(0);
});

test('keys bring the selection into view, and it is there again on the way back', async ({ page }) => {
  await page.keyboard.press('Shift+KeyG');
  await expect(roll(page, 499)).toBeInViewport();
  await page.keyboard.press('k');
  await page.keyboard.press('k');
  await expect(roll(page, 497)).toBeInViewport();
  // Half a page up, twice: the selection follows onto the screen.
  await page.keyboard.press('Control+KeyU');
  await nextFrame(page);
  await page.keyboard.press('Control+KeyU');
  await nextFrame(page);
  await expect(selected(page)).toBeInViewport();
  expect(Number(await selected(page).getAttribute('data-roll-row'))).toBeLessThan(497);
  // To the roll page and back: still in view.
  await page.keyboard.press('g');
  await page.keyboard.press('g');
  await page.keyboard.press('Shift+KeyG');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-component="ScanList"]')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(roll(page, 499)).toBeInViewport();
  // Sleeves: by rows of pages.
  await page.keyboard.press('KeyV');
  await expect(roll(page, 499)).toBeInViewport();
  await page.keyboard.press('g');
  await page.keyboard.press('g');
  await expect(roll(page, 0)).toBeInViewport();
  expect(await scroller(page).evaluate((el) => el.scrollTop)).toBe(0);
});
