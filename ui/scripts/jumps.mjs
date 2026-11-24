// The design-review states of the Claude Design prototype ("SCREENS" tab):
// v6's 13 base states and the M2 ones the app has so far, and how to reach
// each one. The prototype jumps with its own panel; the app has no test UI,
// so it gets there the way a user would, with keys and clicks.

export const JUMPS = [
  ['01', 'Library · strips'],
  ['02', 'Library · sleeves'],
  ['03', 'Sleeve page, full size'],
  ['04', 'Roll page · Portra'],
  ['05', 'Import'],
  ['06', 'Review · CineStill'],
  ['07', 'Edit frame · Lab (Z)'],
  ['08', 'Edit frame · Frame tab'],
  ['09', 'Shortcut sheet (?)'],
  ['10', 'Export dialog'],
  ['11', 'Offline roll'],
  ['12', 'Empty library'],
  ['13', 'B&W roll · HP5'],
  ['14', 'Edit · Frame tab at defaults'],
  ['15', 'Roll page, conversion settings'],
  ['16', 'Edit · Lab with saturation'],
  ['17', 'Edit · Levels, locked frame'],
  ['18', 'Edit · Lab on B&W'],
  ['19', 'Edit · slider focused'],
  ['20', 'Crop mode'],
  ['21', 'Frame corners'],
  ['22', 'Base eyedropper'],
  ['23', 'Neutral picker'],
  ['24', 'Zoom 100%'],
  ['25', 'Zoom 200% with the navigator'],
  ['26', 'Before, uncorrected'],
  ['27', 'Clipping warnings'],
  ['28', 'Paste dialog'],
  ['29', 'CHECK CROP in the Overview'],
  ['34', 'Change setup, confirm'],
  ['35', 'Flat-field missing (Portra)'],
  ['37', 'Relinked, others found'],
  ['38', 'Relink, a different scan'],
  ['39', 'Setup library'],
  ['40', 'Setup, new flat with problems'],
  ['30', 'CHECK CROP in Edit'],
  ['31', 'Import · frame detection'],
  ['32', 'Roll page, rename variant'],
  ['33', 'Roll page, remove a scan'],
  ['41', 'Preferences'],
];

export const URLS = {
  // PROTO_URL serves the handoff from elsewhere (a worktree's copy, say).
  proto: process.env.PROTO_URL ?? 'http://127.0.0.1:8765/' + encodeURIComponent('Film Converter v6.dc.html'),
  // APP_URL points the scripts at another dev server; by default they follow HALID_UI_PORT (vite.config.ts).
  app: process.env.APP_URL ?? `http://127.0.0.1:${process.env.HALID_UI_PORT || 5173}/`,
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

/** Keys, then a click on a button by its text; an app without it (a baseline) is shot as it is. */
const thenClick =
  (text, ...ks) =>
  async (page) => {
    await keys(...ks)(page);
    await page
      .getByRole('button', { name: text })
      .first()
      .click({ timeout: 3000 })
      .catch(() => console.log(`no "${text}" button`));
    await page.waitForTimeout(120);
  };

const HP5_FRAME_5 = ['KeyJ', 'KeyJ', 'KeyJ', 'KeyO', 'KeyL', 'KeyL', 'KeyL', 'KeyL'];

/** The scan-setup library, from the palette. */
const SETUPS = async (page) => {
  await keys('Shift+Semicolon')(page);
  await page.keyboard.type('scan-setup');
  await keys('Enter')(page);
};
/** CineStill 22, the frame detection was unsure of, in Review. */
const CINESTILL_22 = ['KeyO', ...Array(6).fill('ArrowRight')];

// Library order (shot date, newest first): CineStill, Portra, Harbour, HP5, Tri-X, Gold.
const TRI_X = ['Shift+KeyG', 'KeyK', 'Enter'];
const APP = {
  '01': keys(),
  '02': keys('KeyV'),
  '03': keys('KeyV', 'KeyL', 'Space'),
  '04': keys('KeyJ', 'Enter'),
  '05': keys('Control+KeyI'),
  '06': keys('KeyO'), // opens at the first open frame: CineStill 16
  '07': keys('KeyO', 'KeyZ'),
  '08': keys('KeyO', 'KeyZ', 'Digit4'),
  '09': keys('KeyO', 'Shift+Slash'),
  10: keys('KeyO', 'Control+KeyE'),
  11: keys(...TRI_X), // the offline roll
  12: async (page) => {
    // Remove every roll from the library (files are never touched).
    while (await page.locator('[data-component="LibraryRollRow"]').count()) {
      await page.keyboard.press('Enter');
      await page.locator('button', { hasText: 'Remove from library…' }).click();
      await page.waitForTimeout(150);
      await page.keyboard.press('Enter');
      await page.waitForTimeout(150);
    }
    await page.waitForTimeout(2500); // let the last "Removed" toast fade
  },
  13: keys(...HP5_FRAME_5),
  16: keys('KeyO', 'KeyZ', 'KeyE', 'KeyR', 'KeyR'), // K+1 S+2 on frame 16
  // Levels: Lock, then Fine-tune on and the black point +0.03, and back to the image.
  17: keys(
    ...['KeyO', 'KeyZ', 'Digit3', 'Tab', 'Enter'],
    ...['Tab', 'Tab', 'Tab', 'Tab', 'Space', 'Tab', 'Tab'],
    ...['ArrowUp', 'ArrowUp', 'ArrowUp', 'Escape'],
  ),
  14: keys('KeyO', 'ArrowRight', 'KeyZ', 'Digit4'), // frame 17
  18: keys(...HP5_FRAME_5, 'KeyZ'),
  19: keys('KeyO', 'KeyZ', 'Digit4', 'Tab', 'Tab', 'Tab'), // Straighten
  20: keys('KeyO', 'KeyZ', 'KeyC'),
  21: thenClick('Edit corners…', ...CINESTILL_22, 'KeyZ', 'Digit4'),
  22: keys('KeyO', 'KeyZ', 'Digit2', 'Tab', 'ArrowUp'), // Manual: starts on the rebate
  23: thenClick('Pick neutral…', 'KeyO', 'KeyZ'),
  24: keys('KeyO', 'KeyZ', 'Control+Digit1'),
  // v6 pans 260 px across and 120 down: Alt+arrows go 120 at a time.
  25: keys('KeyO', 'KeyZ', 'Control+Digit1', 'Control+Equal', 'Alt+ArrowLeft', 'Alt+ArrowLeft', 'Alt+ArrowUp'),
  // Preferences' before/after set to Uncorrected, then \ held for the shot.
  26: async (page) => {
    await thenClick('Uncorrected · plain inversion', 'KeyO', 'KeyZ', 'Control+Comma')(page);
    await keys('Escape')(page);
    await page.keyboard.down('Backslash');
  },
  27: keys(...CINESTILL_22, 'KeyZ', 'Digit3', 'KeyP'),
  // Copy frame 16 (the clipboard's Copy, as the menu sends it), then Ctrl ⇧ V on 17.
  28: async (page) => {
    await keys('KeyO', 'KeyZ')(page);
    await page.evaluate(() => document.body.dispatchEvent(new Event('copy', { bubbles: true, cancelable: true })));
    await keys('ArrowRight', 'Control+Shift+KeyV')(page);
  },
  29: keys(...CINESTILL_22),
  15: keys('Enter'), // CineStill's roll page
  32: keys('KeyJ', 'Enter', 'KeyJ', 'KeyR'), // Portra · Scan 2 · warm
  33: keys('KeyJ', 'Enter', 'KeyJ', 'KeyJ', 'Shift+Backspace'), // Portra · Scan 1
  // Portra's roll page: Scan 2, changed to the old light box.
  34: keys('KeyJ', 'Enter', 'KeyU', 'ArrowDown', 'ArrowDown', 'Enter'),
  35: keys('KeyJ', 'Enter'),
  // The mock's Locate… picks a folder that holds another scan, then the drive renamed.
  37: async (page) => {
    await thenClick('Locate…', ...TRI_X)(page);
    await keys('Enter')(page);
  },
  38: thenClick('Locate…', ...TRI_X),
  39: SETUPS,
  40: async (page) => {
    await SETUPS(page);
    await thenClick('Replace flat…')(page);
  },
  30: keys(...CINESTILL_22, 'KeyZ', 'Digit4'),
  // An import under way: the mock reads a frame every 110 ms.
  31: async (page) => {
    await keys('Control+KeyI', 'Enter', 'Enter', 'Enter', 'Enter', 'Enter')(page);
    await page.waitForTimeout(400);
  },
  41: keys('Control+Comma'),
};

/** Load a fresh page and bring it to design-review state `n`. */
export async function openJump(page, target, n, query = '') {
  await page.goto(URLS[target] + query, { waitUntil: 'networkidle', timeout: 60000 });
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
