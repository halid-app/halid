// The 13 design-review states of the Claude Design prototype ("SCREENS" tab),
// and how to reach each one. The prototype jumps with its own panel; the app
// has no test UI, so it gets there the way a user would, with keys and clicks.

export const JUMPS = [
  ['01', 'Library · strips'],
  ['02', 'Library · sleeves'],
  ['03', 'Sleeve page, full size'],
  ['04', 'Roll page · Portra'],
  ['05', 'Import'],
  ['06', 'Review · CineStill'],
  ['07', 'Edit frame · Lab (Z)'],
  ['08', 'Edit frame · Tone tab'],
  ['09', 'Shortcut sheet (?)'],
  ['10', 'Export dialog'],
  ['11', 'Offline roll'],
  ['12', 'Empty library'],
  ['13', 'B&W roll · HP5'],
];

export const URLS = {
  proto: 'http://127.0.0.1:8765/' + encodeURIComponent('Film Converter v3.dc.html'),
  // APP_URL points the scripts at another dev server (another worktree, say).
  app: process.env.APP_URL ?? 'http://127.0.0.1:5173/',
};

export const fileName = (n, label) =>
  `${n}-${label
    .replace(/[^a-z0-9]+/gi, '-')
    .replace(/^-|-$/g, '')
    .toLowerCase()}.png`;

const keys =
  (...ks) =>
  async (page) => {
    for (const k of ks) {
      await page.keyboard.press(k);
      await page.waitForTimeout(120);
    }
  };

// Library order (shot date, newest first): CineStill, Portra, Harbour, HP5, Tri-X.
const APP = {
  '01': keys(),
  '02': keys('KeyV'),
  '03': keys('KeyV', 'KeyL', 'Space'),
  '04': keys('KeyJ', 'Enter'),
  '05': keys('Control+KeyI'),
  '06': keys('KeyO'), // opens at the first open frame: CineStill 16
  '07': keys('KeyO', 'KeyZ'),
  '08': keys('KeyO', 'KeyZ', 'Digit5'),
  '09': keys('KeyO', 'Shift+Slash'),
  10: keys('KeyO', 'Control+KeyE'),
  11: keys('Shift+KeyG', 'Enter'), // Tri-X, the offline roll
  12: async (page) => {
    // Remove every roll from the library (files are never touched).
    for (let i = 0; i < 5; i++) {
      await page.keyboard.press('Enter');
      await page.locator('button', { hasText: 'Remove from library…' }).click();
      await page.waitForTimeout(150);
      await page.keyboard.press('Enter');
      await page.waitForTimeout(150);
    }
    await page.waitForTimeout(2500); // let the last "Removed" toast fade
  },
  13: keys('KeyJ', 'KeyJ', 'KeyJ', 'KeyO', 'KeyL', 'KeyL', 'KeyL', 'KeyL'), // HP5, frame 5
};

/** Load a fresh page and bring it to design-review state `n`. */
export async function openJump(page, target, n) {
  await page.goto(URLS[target], { waitUntil: 'networkidle', timeout: 60000 });
  await page.evaluate(() => document.fonts.ready);
  if (target === 'proto') {
    const nav = page.locator('button', { hasText: /^SCREENS$/ });
    await nav.click();
    await page.waitForTimeout(200);
    await page
      .locator('button')
      .filter({ has: page.locator(`span:text-is("${n}")`) })
      .first()
      .click();
  } else {
    await APP[n](page);
  }
  await page.waitForTimeout(500);
  // Park the mouse so hover states match.
  await page.mouse.move(1439, 600);
}

/** Wait until the visible images have loaded. */
export async function settle(page) {
  await page.waitForLoadState('networkidle').catch(() => {});
  await page.evaluate(async () => {
    const imgs = [...document.images].filter((i) => i.getBoundingClientRect().width > 0);
    await Promise.all(
      imgs.map((i) =>
        i.complete
          ? 0
          : new Promise((r) => {
              i.onload = i.onerror = r;
              setTimeout(r, 4000);
            }),
      ),
    );
  });
  await page.waitForTimeout(300);
}
