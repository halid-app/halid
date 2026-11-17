// The frame corners' loupe (§10.2) never covers a corner's handle, or the
// SIDEBAR button: a handle dragged into its spot, a frame that fills the
// capture, all four at its corners, each corner selected; at the usual window
// and the smallest, with the sidebar shown and hidden.
import type { Page } from '@playwright/test';
import { expect, test } from './fixtures';

const loupe = (page: Page) => page.locator('[data-component="Loupe"]');
const handle = (page: Page, i: number) => page.locator('[data-component="CornerHandle"]').nth(i);

/**
 * What the loupe comes over, of the four handles and the SIDEBAR button,
 * once React has drawn what the last move changed: it is round, so its
 * circle against each one's box. Measured in the page, one round trip a
 * step rather than one a box: on a slow runner those round trips were about
 * half the test's time, and ran it out of time (#395).
 */
const covered = (page: Page) =>
  page.evaluate(async () => {
    await new Promise(requestAnimationFrame);
    const loupe = document.querySelector('[data-component="Loupe"]');
    const handles = [...document.querySelectorAll('[data-component="CornerHandle"]')];
    if (!loupe || handles.length !== 4) return [`${loupe ? 'a' : 'no'} loupe, ${handles.length} handles`];
    const l = loupe.getBoundingClientRect();
    const r = l.width / 2;
    const [cx, cy] = [l.x + r, l.y + r];
    const sidebar = [...document.querySelectorAll('button')].filter((b) => b.textContent?.startsWith('SIDEBAR'));
    const kept = [
      ...handles.map((el, i) => [`handle ${i}`, el] as const),
      ...sidebar.map((el) => ['the SIDEBAR button', el] as const),
    ];
    return kept.flatMap(([name, el]) => {
      const b = el.getBoundingClientRect();
      const dx = Math.max(b.x - cx, 0, cx - b.x - b.width);
      const dy = Math.max(b.y - cy, 0, cy - b.y - b.height);
      return Math.hypot(dx, dy) < r ? [name] : [];
    });
  });

const centre = async (page: Page, i: number) => {
  const b = (await handle(page, i).boundingBox())!;
  return [b.x + b.width / 2, b.y + b.height / 2] as const;
};

/** Drag a handle to a point of the page in small steps, checking the loupe at each. */
async function dragThrough(page: Page, i: number, to: readonly [number, number], where: string) {
  const [x0, y0] = await centre(page, i);
  await page.mouse.move(x0, y0);
  await page.mouse.down();
  const steps = 16;
  for (let s = 1; s <= steps; s++) {
    await page.mouse.move(x0 + ((to[0] - x0) * s) / steps, y0 + ((to[1] - y0) * s) / steps);
    expect(await covered(page), `${where}, step ${s}`).toEqual([]);
  }
  await page.mouse.up();
}

for (const [name, size] of [
  ['1440×900', { width: 1440, height: 900 }],
  ['960×500', { width: 960, height: 500 }],
] as const) {
  for (const sidebar of ['shown', 'hidden'] as const) {
    test(`the loupe keeps off every handle at ${name}, the sidebar ${sidebar}`, async ({ page }) => {
      await page.setViewportSize(size);
      // Edit's Frame tab, then Edit corners….
      for (const key of ['KeyO', 'KeyZ', 'Digit4']) await page.keyboard.press(key);
      await page.getByRole('button', { name: 'Edit corners…' }).click();
      if (sidebar === 'hidden') await page.keyboard.press('Control+KeyB');
      await expect(loupe(page)).toBeVisible();
      expect(await covered(page), 'as detected').toEqual([]);

      // The top right corner dragged onto the loupe's centre.
      const l = (await loupe(page).boundingBox())!;
      await dragThrough(page, 1, [l.x + l.width / 2, l.y + l.height / 2], 'onto the loupe');

      // A frame that fills the capture, as a real scan's does, then one out to its very corners:
      // each corner of the light table has a handle near it. Each corner dragged there, then
      // each selected in turn.
      const view = (await page.locator('[data-component="CornersOverlay"]').boundingBox())!;
      for (const inset of [0.06, 0]) {
        const corners = [
          [inset, inset],
          [1 - inset, inset],
          [1 - inset, 1 - inset],
          [inset, 1 - inset],
        ].map(([x, y]) => [view.x + x * view.width, view.y + y * view.height] as const);
        for (let i = 0; i < 4; i++) await dragThrough(page, i, corners[i], `corner ${i} to ${inset} in`);
        for (let i = 0; i < 4; i++) {
          await page.keyboard.press('Tab');
          expect(await covered(page), `${inset} in, after Tab ${i + 1}`).toEqual([]);
        }
      }
    });
  }
}
