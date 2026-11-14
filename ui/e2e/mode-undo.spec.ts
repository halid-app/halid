// Undo in Edit's modes (§10.2), in Chrome with the mouse and the keys: Ctrl Z
// takes back the mode's own steps, newest first (a drag, a run of one key),
// Ctrl ⇧Z puts them back, and ↵ applies the result as one change, which
// Edit's Ctrl Z undoes.
import { expect, test, type Locator, type Page } from '@playwright/test';

let errors: string[] = [];

test.beforeEach(async ({ page }) => {
  errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await page.route('https://picsum.photos/**', (r) =>
    r.fulfill({ contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" width="3" height="2"/>' }),
  );
  await page.goto('/');
  await expect(page.getByText('CineStill 400D · Sep 2026').first()).toBeVisible();
  // Edit's Frame tab.
  for (const key of ['KeyO', 'KeyZ', 'Digit4']) await page.keyboard.press(key);
});

test.afterEach(() => expect(errors).toEqual([]));

const toast = (page: Page) => page.locator('[data-component="Toast"]');
const handles = (page: Page) => page.locator('[data-component="CornerHandle"]');

/** Where each corner's handle is, its centre in the page's pixels, rounded. */
const corners = async (page: Page) =>
  Promise.all(
    [0, 1, 2, 3].map(async (i) => {
      const b = (await handles(page).nth(i).boundingBox())!;
      return [Math.round(b.x + b.width / 2), Math.round(b.y + b.height / 2)];
    }),
  );

/** Drag what's under `el`'s centre by (dx, dy), in small moves. */
async function dragBy(page: Page, el: Locator, dx: number, dy: number) {
  const b = (await el.boundingBox())!;
  const [x, y] = [b.x + b.width / 2, b.y + b.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + dx, y + dy, { steps: 12 });
  await page.mouse.up();
}

test('the frame’s corners: Ctrl Z takes back a drag and a run of arrows, Ctrl ⇧Z puts them back', async ({ page }) => {
  await page.getByRole('button', { name: 'Edit corners…' }).click();
  await expect(handles(page)).toHaveCount(4);
  const start = await corners(page);

  // The top right corner dragged in, then the bottom right nudged left by a run of arrows.
  await dragBy(page, handles(page).nth(1), -60, 40);
  const dragged = await corners(page);
  expect(dragged[1]).not.toEqual(start[1]);
  await page.keyboard.press('Tab');
  for (let i = 0; i < 4; i++) await page.keyboard.press('Shift+ArrowLeft');
  const nudged = await corners(page);
  expect(nudged[2][0]).toBeLessThan(start[2][0]);

  await page.keyboard.press('Control+KeyZ');
  await expect(toast(page)).toHaveText('Undo');
  expect(await corners(page)).toEqual(dragged);
  await page.keyboard.press('Control+KeyZ');
  expect(await corners(page)).toEqual(start);
  await page.keyboard.press('Control+Shift+KeyZ');
  await expect(toast(page)).toHaveText('Redo');
  expect(await corners(page)).toEqual(dragged);

  // Applied, they are one change to the frame, which Edit's Ctrl Z undoes.
  await page.keyboard.press('Enter');
  await expect(toast(page)).toHaveText(/^Corners placed on frame \d+$/);
  await expect(handles(page)).toHaveCount(0);
  await page.keyboard.press('Control+KeyZ');
  await expect(toast(page)).toHaveText('Undo');
  await page.getByRole('button', { name: 'Edit corners…' }).click();
  expect(await corners(page)).toEqual(start);
});

test('crop mode: Ctrl Z takes back the box dragged, then its edge pulled in', async ({ page }) => {
  await page.keyboard.press('KeyC');
  const box = page.locator('[data-component="CropBox"]');
  const at = async () => {
    const b = (await box.boundingBox())!;
    return [b.x, b.y, b.width, b.height].map(Math.round);
  };
  const start = await at();
  for (let i = 0; i < 6; i++) await page.keyboard.press('Alt+Shift+ArrowRight');
  await expect.poll(at).not.toEqual(start);
  const pulled = await at();
  await dragBy(page, box, 40, 0);
  await expect.poll(at).not.toEqual(pulled);

  await page.keyboard.press('Control+KeyZ');
  await expect.poll(at).toEqual(pulled);
  await page.keyboard.press('Control+KeyZ');
  await expect.poll(at).toEqual(start);
  // Nothing before the mode opened: the mode stays, the box as it was.
  await page.keyboard.press('Control+KeyZ');
  await expect(page.locator('[data-component="ModeBar"]')).toContainText('CROP');
  expect(await at()).toEqual(start);
});
