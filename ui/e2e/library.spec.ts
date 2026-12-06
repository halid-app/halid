// NFR-PERF-08 in the browser build: a library of 500 rolls draws only what's near the screen.
import type { Page } from '@playwright/test';
import { expect, test } from './fixtures';

/** A screen's worth and one either side; three rows of half-frame sleeve pages come close. */
const LIMIT = 1500;

const scroller = (page: Page) => page.locator('[data-scroller="lib"]');
const roll = (page: Page, i: number) => page.locator(`[data-roll-row="${i}"]`);
const selected = (page: Page) => page.locator('[data-roll-row][aria-current="true"]');
const nextFrame = (page: Page) =>
  page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));

test.use({
  start: {
    url: '/?rolls=500',
    shows: '[data-component="TopBar"]:has-text("500 rolls")',
    // A picture that arrives redraws its frame, which isn't what's measured.
    photos: 'never',
  },
});

/** Each stop waits for the redraw, not a few frames, and the next goes at once (#399). */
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
    await expect(roll(page, 499)).toBeInViewport();
  });
}

test('a strip fades out at an edge it runs on past, and follows the frame h and l mark (FR-LIB-07, #591)', async ({
  page,
}) => {
  const edge = (side: string) => roll(page, 0).locator(`[data-part="${side}"]`);
  const marked = roll(page, 0).locator('[data-component="EdgePrint"] .text-accent');
  await expect(edge('after')).toBeVisible();
  await expect(edge('before')).toHaveCount(0);
  await page.keyboard.press('l');
  await expect(marked).toHaveText('▲ 1');
  await expect(edge('before')).toHaveCount(0);
  for (let i = 0; i < 40; i++) await page.keyboard.press('l');
  await expect(edge('before')).toBeVisible();
  await expect(edge('after')).toHaveCount(0);
  await expect(marked).toBeInViewport();
  for (let i = 0; i < 40; i++) await page.keyboard.press('h');
  await expect(marked).toHaveText('▲ 1');
  await expect(edge('before')).toHaveCount(0);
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

/** The first roll whose row the library's bottom edge cuts, and a point on its name. */
async function cutRoll(page: Page) {
  const view = (await scroller(page).boundingBox())!;
  const bottom = view.y + view.height;
  for (const row of await page.locator('[data-roll-row]').all()) {
    const box = (await row.boundingBox())!;
    const name = (await row.locator('button[title]').boundingBox())!;
    if (box.y + box.height > bottom && name.y + name.height < bottom)
      return { i: Number(await row.getAttribute('data-roll-row')), x: name.x + 8, y: name.y + name.height / 2 };
  }
  throw new Error('no roll cut by the bottom edge');
}

// #712: the selection scrolled into view under the pointer, so the click missed what it pressed.
test('a click on the name of a roll the bottom edge cuts opens its roll page', async ({ page }) => {
  const cut = await cutRoll(page);
  await page.mouse.click(cut.x, cut.y);
  await expect(page.locator('[data-component="ScanList"]')).toBeVisible();
});

test('a double-click on the row of a roll the bottom edge cuts selects it, and the list stays still', async ({
  page,
}) => {
  const cut = await cutRoll(page);
  const top = await scroller(page).evaluate((el) => el.scrollTop);
  await page.mouse.dblclick(cut.x + 600, cut.y);
  await expect(selected(page)).toHaveAttribute('data-roll-row', String(cut.i));
  expect(await scroller(page).evaluate((el) => el.scrollTop)).toBe(top);
  // A key still brings it into view.
  await page.keyboard.press('j');
  await page.keyboard.press('k');
  await expect(roll(page, cut.i)).toBeInViewport({ ratio: 1 });
});
