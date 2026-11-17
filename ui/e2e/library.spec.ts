// NFR-PERF-08 in the browser build: a library of 500 rolls draws only what's
// near the screen, in both views, however far it's scrolled, and keys bring
// the selection into view.
import { expect, test as base, type Page } from '@playwright/test';

/**
 * Frames in the DOM at any moment: a screen's worth and one either side,
 * whatever the library's size (17,048 frames here). Three rows of sleeve
 * pages of 72-frame half-frame rolls come close.
 */
const LIMIT = 1500;
/** How long the mock has to start: it reads every scan's files, slow on a CI runner. */
const START = 60_000;

const scroller = (page: Page) => page.locator('[data-scroller="lib"]');
const roll = (page: Page, i: number) => page.locator(`[data-roll-row="${i}"]`);
const selected = (page: Page) => page.locator('[data-roll-row][aria-current="true"]');
const nextFrame = (page: Page) =>
  page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));

let errors: string[] = [];

const test = base.extend<{ library: void }>({
  // The 500-roll library, started. The start isn't what's measured here, so
  // it has a timeout of its own: a hook's time would count against the test's.
  library: [
    async ({ page }, use) => {
      errors = [];
      page.on('pageerror', (e) => errors.push(e.message));
      // The mock's stock photos come over the network: here they never
      // arrive. A picture that arrives redraws its frame, which isn't what's
      // measured, and on a slow runner costs a scroll far more than drawing
      // the rows does: one that's too slow to count as a fling loads them all.
      await page.route('https://picsum.photos/**', () => {});
      await page.goto('/?rolls=500');
      await expect(page.locator('[data-component="TopBar"]')).toContainText('500 rolls', { timeout: START });
      await use();
    },
    { auto: true, timeout: START },
  ],
});

test.afterEach(() => expect(errors).toEqual([]));

/**
 * Scrolls `el` to its end in stops at most `step` pixels apart, and gives
 * the most frames in the DOM at any stop. Each stop waits until the list has
 * redrawn its bands there: a wait of a few frames let a slow runner's walk
 * run ahead of the drawing and count the stop before. In the page, the walk
 * is one round trip, not three a stop (#303).
 *
 * The next stop starts as soon as the list has redrawn, as fast as it can
 * draw. Rows that left state to set after each redraw tripped React's limit
 * on updates in a row at that pace, about halfway down the strips: in
 * WebKit, the window showed its error page in place of the library (#399).
 */
const walk = async (el: Element, step: number) => {
  const bands = el.firstElementChild!;
  const end = el.scrollHeight - el.clientHeight;
  const frames = () => document.querySelectorAll('[data-component="Frame"]').length;
  // Evenly apart: every stop moves further than a band is tall, so it redraws.
  const stops = Math.ceil(end / step);
  let most = frames();
  for (let i = 1; i <= stops; i++) {
    await new Promise<void>((drawn) => {
      const redraw = new MutationObserver(() => {
        redraw.disconnect();
        drawn();
      });
      redraw.observe(bands, { childList: true });
      el.scrollTop = Math.round((end * i) / stops);
    });
    most = Math.max(most, frames());
  }
  return { end, most };
};

for (const view of ['strips', 'sleeves'] as const) {
  test(`scrolling through 500 rolls keeps a few screens in the DOM (${view})`, async ({ page }) => {
    if (view === 'sleeves') {
      await page.keyboard.press('KeyV');
      // The walk measures the list as it starts: on the sleeves.
      await expect(scroller(page)).toHaveAttribute('data-screen-label', 'Library sleeves');
    }
    const { end, most } = await scroller(page).evaluate(walk, 1200);
    expect(end).toBeGreaterThan(50_000);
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
