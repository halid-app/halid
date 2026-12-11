// Same steps on the prototype and the app: scenarios.mjs proto|app [--only a,b] [--size 960x500], then diff.mjs.
import { chromium } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { openJump, settle } from './jumps.mjs';

const args = process.argv.slice(2);
const target = args[0] || 'app';
const onlyArg = args.indexOf('--only');
const only = onlyArg >= 0 ? args[onlyArg + 1].split(',') : null;
// `--size 960x500`: another viewport, shot into its own folder.
const sizeArg = args.indexOf('--size');
const size = sizeArg >= 0 ? args[sizeArg + 1] : null;
const [width, height] = size ? size.split('x').map(Number) : [1440, 900];
const out = `.shots/scenarios-${target}${size ? `-${size}` : ''}`;
mkdirSync(out, { recursive: true });

/** On the import's folder step: the folder picker's third folder, CineStill's, whose question opens at once. */
const CINESTILL = [{ key: 'Enter' }, { key: 'KeyF' }, { key: 'KeyF', wait: 600 }];
/** CineStill's roll removed from the library, from the palette: its folder keeps its settings. */
const REMOVED = [
  { key: 'Shift+Semicolon' },
  { type: 'remove cinestill' },
  { key: 'Enter' },
  { key: 'Enter', says: 'Removed from library' },
];
const ENTER = { key: 'Enter' };
/** CineStill's folder started over at import, and the new roll's page, from Edit. */
const STARTED_OVER = [
  ...REMOVED,
  { key: 'Control+KeyI' },
  ...CINESTILL,
  { key: 'KeyS' },
  { key: 'Enter', wait: 6000 },
  { key: 'Enter', wait: 600 },
  { key: 'Control+BracketLeft', wait: 600 },
];

/** The smallest window the app is laid out for. */
const SMALL = { width: 960, height: 500 };
const PREFS = [{ key: 'Control+Comma' }];
const KEYS = [...PREFS, { click: 'button', text: 'Change keys…' }];
/** Crop mode's key changed to ⇧G, from Keys' search. */
const KEY_CHANGED = [...KEYS, { key: 'Slash' }, { type: 'crop' }, ENTER, { key: 'Shift+KeyG' }];
/** Each of the mock's three setups deleted: Delete setup…, then again to confirm. */
const NO_SETUPS = [
  { key: 'Shift+Semicolon' },
  { type: 'scan-setup' },
  ENTER,
  ...Array(6).fill({ click: '[data-screen-label="Scan-setup library"] button', text: /^Delete/ }),
];

/** The sample folder's setup step: the prototype walks its steps, the app's repeat roll has it a key away (FR-IMP-11). */
const TO_SETUP = [ENTER, ...[1, 2, 3].map(() => ({ key: 'Enter', proto: true })), { key: 'KeyU', app: true }];
const BACK = { key: 'Backspace', app: true };

// Each starts from a design-review state; `app`: only the app has it; `query`: the mock's options; `viewport`: other than 1440×900.
const SCENARIOS = [
  { name: 'review-strip', jump: '06', steps: [{ key: 'KeyV' }] },
  { name: 'review-single', jump: '06', steps: [{ key: 'KeyV' }, { key: 'KeyV' }] },
  { name: 'review-surround-dark', jump: '06', steps: [{ key: 'KeyB' }] },
  { name: 'review-next-strip', jump: '06', steps: [{ key: 'KeyJ' }, { key: 'KeyL' }] },
  { name: 'review-accept', jump: '06', steps: [{ key: 'Enter' }, { key: 'KeyX' }] },
  // FR-LAB-11: Ctrl+Z right after a decision takes it back, and says what it did.
  { name: 'review-undo-strip', jump: '06', app: true, steps: [{ key: 'Shift+Enter' }, { key: 'Control+KeyZ' }] },
  {
    name: 'review-undo-keys',
    jump: '06',
    app: true,
    steps: [{ key: 'Shift+Slash' }, { key: 'Slash' }, { type: 'undo' }],
  },
  { name: 'edit-corrections', jump: '07', steps: [{ key: 'KeyW' }, { key: 'KeyW' }, { key: 'KeyU' }, { key: 'KeyD' }] },
  { name: 'edit-undo-accept', jump: '07', app: true, steps: [{ key: 'Enter' }, { key: 'Control+KeyZ' }] },
  { name: 'edit-levels-tab', jump: '07', steps: [{ key: 'Digit3' }] },
  // FR-LAB-13: a B&W roll's Lab tab, and its C key refused.
  { name: 'edit-lab-bw', jump: '18', app: true, steps: [{ key: 'KeyU' }] },
  { name: 'edit-surround-mid', jump: '07', steps: [{ key: 'KeyB' }, { key: 'KeyB' }] },
  // The exposure hint under the EV, by key; then the sidebar hidden, its readout under the picture.
  { name: 'edit-exposure-hint', jump: '07', app: true, steps: [1, 2, 3].map(() => ({ key: 'Shift+KeyW' })) },
  {
    name: 'edit-sidebar-hidden',
    jump: '07',
    app: true,
    steps: [{ key: 'Control+KeyB', toast: 'Sidebar hidden' }],
  },
  { name: 'bw-edit', jump: '13', steps: [{ key: 'KeyZ' }] },
  {
    name: 'library-filter',
    jump: '01',
    steps: [
      { key: 'KeyF', app: true },
      // The prototype's Process is a button; the app's is a menu, chosen here from the palette.
      { click: '[data-component="FilterBar"] button', text: 'C-41', proto: true },
      { key: 'Shift+Semicolon', app: true },
      { type: 'filter c-41', app: true },
      { key: 'Enter', app: true },
    ],
  },
  { name: 'library-select', jump: '01', steps: [{ key: 'KeyJ' }, { key: 'KeyJ' }] },
  { name: 'sleeves-select', jump: '02', steps: [{ key: 'KeyL' }, { key: 'KeyL' }] },
  { name: 'palette', jump: '01', steps: [{ key: 'Shift+Semicolon' }] },
  { name: 'palette-query', jump: '01', steps: [{ key: 'Shift+Semicolon' }, { type: 'portra' }] },
  { name: 'roll-date-picker', jump: '04', steps: [{ click: '#roll-from' }] },
  // C: into the selected variant's conversion settings, and the hint line follows.
  { name: 'roll-conversion', jump: '04', app: true, steps: [{ key: 'KeyC' }] },
  { name: 'roll-stock-picker', jump: '04', steps: [{ click: 'input[placeholder="Search film stocks…"]' }] },
  { name: 'roll-delete-variant', jump: '04', steps: [{ key: 'KeyJ' }, { key: 'Backspace' }] },
  { name: 'roll-remove', jump: '04', steps: [{ click: 'button', text: 'Remove from library…' }] },
  { name: 'import-folder-empty', jump: '05', app: true, steps: [] },
  { name: 'import-folder', jump: '05', steps: [{ key: 'Enter' }] },
  {
    name: 'import-roll',
    jump: '05',
    steps: [...TO_SETUP.slice(0, 2), { key: 'KeyU', app: true }, BACK, BACK, { key: 'KeyJ' }],
  },
  { name: 'import-metadata', jump: '05', steps: [...TO_SETUP.slice(0, 3), { key: 'KeyU', app: true }, BACK] },
  // A scan date typed in a form it can't read (FR-IMP-07).
  {
    name: 'import-metadata-unread-date',
    jump: '05',
    app: true,
    steps: [ENTER, { key: 'KeyU' }, BACK, { click: 'input[aria-label="Scan date"]' }, { type: '/11' }],
  },
  // The flat-field's picture (FR-IMP-06): the folder's own, then a file picked.
  { name: 'import-setup', jump: '05', steps: TO_SETUP },
  { name: 'import-setup-emulsion', jump: '05', steps: [...TO_SETUP, { key: 'KeyS', app: true }] },
  {
    name: 'import-setup-file',
    jump: '05',
    steps: [...TO_SETUP, { click: '[role="radio"]', text: 'Choose another file…' }],
  },
  { name: 'import-setup-none', jump: '05', steps: [...TO_SETUP, { key: 'KeyK' }] },
  // A folder being read, its files a while each; then another while one is on show.
  { name: 'import-folder-reading', app: true, query: '?glanceMs=60', jump: '05', steps: [{ key: 'Enter', wait: 700 }] },
  {
    name: 'import-folder-reading-next',
    app: true,
    query: '?glanceMs=60',
    jump: '05',
    steps: [
      { key: 'Enter', wait: 3000 },
      { key: 'ArrowLeft', wait: 700 },
    ],
  },
  {
    name: 'import-progress',
    jump: '05',
    steps: [...TO_SETUP.slice(0, 4), ENTER, { wait: 5000 }],
  },
  // FR-IMP-09, which the prototype hasn't: CineStill's folder, imported before.
  { name: 'import-settings-library', jump: '05', app: true, steps: CINESTILL },
  {
    name: 'import-settings-notice',
    jump: '01',
    app: true,
    steps: [...REMOVED, { key: 'Control+KeyI' }, ...CINESTILL, { key: 'Escape' }],
  },
  { name: 'import-settings-saved', jump: '01', app: true, steps: [...REMOVED, { key: 'Control+KeyI' }, ...CINESTILL] },
  {
    name: 'import-settings-start-over',
    jump: '01',
    app: true,
    steps: [...REMOVED, { key: 'Control+KeyI' }, ...CINESTILL, { key: 'KeyS' }],
  },
  // The dialogs on the one frame (SheetDialog): Close at the top right, hints at the bottom left.
  { name: 'keys-dialog', jump: '41', app: true, steps: [{ click: 'button', text: 'Change keys…' }] },
  { name: 'help-sheet', jump: '01', app: true, steps: [{ key: 'F1' }] },
  { name: 'welcome', jump: '01', app: true, steps: [{ key: 'Shift+Semicolon' }, { type: 'welcome' }, ENTER] },
  { name: 'recipe-library', jump: '07', app: true, steps: [{ key: 'Shift+Semicolon' }, { type: 'recipes' }, ENTER] },
  { name: 'export-queue-empty', jump: '01', app: true, steps: [{ key: 'Control+KeyJ' }] },
  // FR-DATA-08: started over at import, then on the new roll's page.
  // Export: a read-only scan folder (Harbour), files already there to replace, the queue and the toast.
  { name: 'export-blocked-folder', jump: '01', steps: [{ key: 'KeyJ' }, { key: 'KeyJ' }, { key: 'Control+KeyE' }] },
  {
    name: 'export-replace',
    jump: '10',
    app: true,
    steps: [{ key: 'KeyS' }, { click: 'button', text: 'Replace' }, { key: 'KeyS' }],
  },
  { name: 'export-cancel-twice', jump: '10', steps: [{ key: 'KeyA' }, { key: 'Control+KeyJ' }, { key: 'Backspace' }] },
  { name: 'export-finished-toast', jump: '10', app: true, steps: [{ key: 'KeyA', wait: 6500 }] },
  { name: 'export-queue-retry', jump: '10', app: true, steps: [{ key: 'KeyA', wait: 6500 }, { key: 'Control+KeyJ' }] },
  {
    name: 'export-presets',
    jump: '01',
    app: true,
    steps: [{ key: 'Shift+Semicolon' }, { type: 'save the export settings' }, ENTER, { key: 'Escape', wait: 400 }],
  },
  { name: 'roll-earlier-settings', jump: '01', app: true, steps: STARTED_OVER },
  {
    name: 'roll-bring-back',
    jump: '01',
    app: true,
    steps: [...STARTED_OVER, { key: 'Shift+Semicolon' }, { type: 'bring back' }, ENTER],
  },
  // FR-KEY-09: the palette's roll commands name the library's selected roll; Help and Preferences at the end.
  {
    name: 'palette-selected-roll',
    jump: '01',
    app: true,
    steps: [{ key: 'KeyJ' }, { key: 'KeyJ' }, { key: 'Shift+Semicolon' }, { type: 'remove' }],
  },
  { name: 'palette-no-match', jump: '01', app: true, steps: [{ key: 'Shift+Semicolon' }, { type: 'xyzzy' }] },
  {
    name: 'palette-end',
    jump: '06',
    app: true,
    steps: [{ key: 'Shift+Semicolon' }, ...Array.from({ length: 100 }, () => ({ key: 'ArrowDown', wait: 10 }))],
  },
  // Preferences and its Keys (§10.5, FR-KEY-06), at the smallest window too.
  { name: 'prefs', jump: '01', app: true, steps: PREFS },
  { name: 'prefs-small', jump: '01', app: true, viewport: SMALL, steps: PREFS },
  { name: 'prefs-keys', jump: '01', app: true, steps: KEYS },
  { name: 'prefs-keys-small', jump: '01', app: true, viewport: SMALL, steps: KEYS },
  {
    name: 'prefs-keys-all-back',
    jump: '01',
    app: true,
    steps: [...KEY_CHANGED, { click: 'button', text: 'All back to the preset…' }],
  },
  { name: 'setups-empty', jump: '01', app: true, steps: NO_SETUPS },
];

const browser = await chromium.launch({ channel: 'chrome', headless: true });
const page = await browser.newPage({ viewport: { width, height } });
page.on('pageerror', (e) => console.log('pageerror:', e.message.slice(0, 200)));

for (const sc of SCENARIOS) {
  if (only && !only.includes(sc.name)) continue;
  if (sc.app && target !== 'app') continue;
  // A fresh page per scenario so earlier steps never leak into the next.
  await page.setViewportSize(sc.viewport ?? { width, height });
  await openJump(page, target, sc.jump, sc.query);
  for (const st of sc.steps) {
    // `app`: a step only the app needs (the prototype always shows its filters).
    if (st.app && target !== 'app') continue;
    // `proto`: a step only the prototype needs (its import walks every step).
    if (st.proto && target === 'app') continue;
    if (st.key) await page.keyboard.press(st.key);
    if (st.click)
      await page
        .locator(st.click, st.text ? { hasText: st.text } : {})
        .first()
        .click();
    if (st.type) await page.keyboard.type(st.type, { delay: 20 });
    // `says`: wait for the status line to say it.
    if (st.says) await page.locator('[data-component="StatusLine"]', { hasText: st.says }).waitFor();
    await page.waitForTimeout(st.wait ?? 250);
  }
  const view = sc.viewport ?? { width, height };
  await page.mouse.move(view.width - 1, Math.round(view.height * 0.66));
  await settle(page);
  await page.screenshot({ path: `${out}/${sc.name}.png` });
  console.log(`${out}/${sc.name}.png`);
}
await browser.close();
