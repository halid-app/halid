// A frame rendered again keeps the picture on show until its new one has come (§9.4).
import type { Locator, Page, Route } from '@playwright/test';
import { expect, test } from './fixtures';

const revOf = (url: string) => Number(new URL(url).searchParams.get('rev'));
/** The mock's tile is 720 px wide; a view's own size and the detail are larger. */
const isTile = (r: Route) => new URL(r.request().url()).pathname.includes('/720/');

/** One colour, so a screenshot says which picture is on show. */
const solid = (r: Route, fill: string) =>
  r.fulfill({
    contentType: 'image/svg+xml',
    body: `<svg xmlns="http://www.w3.org/2000/svg" width="3" height="2"><rect width="3" height="2" fill="${fill}"/></svg>`,
  });

/** The strongest channel at the middle of what `el` shows: the look's filter and tint keep it. */
async function shows(page: Page, el: Locator): Promise<'red' | 'green' | 'blue'> {
  const png = (await el.screenshot()).toString('base64');
  return page.evaluate(async (png) => {
    const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
    const ctx = new OffscreenCanvas(bitmap.width, bitmap.height).getContext('2d')!;
    ctx.drawImage(bitmap, 0, 0);
    const [r, g, b] = ctx.getImageData(bitmap.width >> 1, bitmap.height >> 1, 1, 1).data;
    return r > g && r > b ? 'red' : g > b ? 'green' : 'blue';
  }, png);
}

test('a frame rendered again keeps its picture on show until the new one has come (#736)', async ({ page }) => {
  // Each frame in Review shows its own size (blue) over its tile (red); the next revision's own size is green.
  let shown = Infinity;
  const held: Route[] = [];
  await page.route('https://picsum.photos/**', (r) =>
    revOf(r.request().url()) <= shown ? solid(r, isTile(r) ? 'red' : 'blue') : void held.push(r),
  );
  await page.keyboard.press('o'); // CineStill frame 16, in Review's Overview
  const frame = page.locator('[data-component="StripFrame"] [data-component="Frame"]').nth(15);
  const picture = frame.locator('img').last();
  await expect(picture).toHaveJSProperty('complete', true);
  expect(await shows(page, frame)).toBe('blue');
  shown = revOf((await picture.getAttribute('src'))!);

  // A new step size renders every frame again (FR-LAB-04).
  await page.keyboard.press('Control+Comma');
  const sheet = page.locator('[data-component="PreferencesSheet"]');
  await sheet.locator('[data-ctl="stepDensity"]').focus();
  await page.keyboard.press('ArrowUp');
  // The first Esc lets go of the slider (§7.4).
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await expect(sheet).toBeHidden();

  // Until its new picture comes, the old one stays on show, not the tile under it.
  await expect.poll(async () => revOf((await picture.getAttribute('src'))!)).toBeGreaterThan(shown);
  const next = await picture.getAttribute('src');
  await expect.poll(() => held.some((r) => r.request().url() === next)).toBe(true);
  expect(await shows(page, frame)).toBe('blue');

  for (const r of held.splice(0)) await solid(r, isTile(r) ? 'red' : 'green');
  await expect.poll(() => shows(page, frame)).toBe('green');
});
