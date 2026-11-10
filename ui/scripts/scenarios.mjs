// Drive the prototype and the app through the same interactions and
// screenshot the result, for states the 13 review states don't cover.
//   node scripts/scenarios.mjs proto|app [--only name,name]
// Then: node scripts/diff.mjs --dir scenarios
import { chromium } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { openJump, settle } from './jumps.mjs';

const args = process.argv.slice(2);
const target = args[0] || 'app';
const onlyArg = args.indexOf('--only');
const only = onlyArg >= 0 ? args[onlyArg + 1].split(',') : null;
const out = `.shots/scenarios-${target}`;
mkdirSync(out, { recursive: true });

/** On the import's folder step: the folder picker's third folder, CineStill's. */
const CINESTILL = [{ key: 'Enter' }, { key: 'KeyF' }, { key: 'KeyF', wait: 600 }];
/** CineStill's roll removed from the library, from the palette: its folder keeps its settings. */
const REMOVED = [
  { key: 'Shift+Semicolon' },
  { type: 'remove cinestill' },
  { key: 'Enter' },
  { key: 'Enter', wait: 600 },
];
const ENTER = { key: 'Enter' };

// Each scenario starts from a design-review state (scripts/jumps.mjs), then
// runs steps. `app`: a scenario only the app has, with no prototype state to compare.
const SCENARIOS = [
  { name: 'review-strip', jump: '06', steps: [{ key: 'KeyV' }] },
  { name: 'review-single', jump: '06', steps: [{ key: 'KeyV' }, { key: 'KeyV' }] },
  { name: 'review-surround-dark', jump: '06', steps: [{ key: 'KeyB' }] },
  { name: 'review-next-strip', jump: '06', steps: [{ key: 'KeyJ' }, { key: 'KeyL' }] },
  { name: 'review-accept', jump: '06', steps: [{ key: 'Enter' }, { key: 'KeyX' }] },
  { name: 'edit-corrections', jump: '07', steps: [{ key: 'KeyW' }, { key: 'KeyW' }, { key: 'KeyU' }, { key: 'KeyD' }] },
  { name: 'edit-levels-tab', jump: '07', steps: [{ key: 'Digit3' }] },
  { name: 'edit-surround-mid', jump: '07', steps: [{ key: 'KeyB' }, { key: 'KeyB' }] },
  { name: 'bw-edit', jump: '13', steps: [{ key: 'KeyZ' }] },
  {
    name: 'library-filter',
    jump: '01',
    steps: [
      { key: 'KeyF', app: true },
      { click: '[data-component="FilterBar"] button', text: 'C-41' },
    ],
  },
  { name: 'library-select', jump: '01', steps: [{ key: 'KeyJ' }, { key: 'KeyJ' }] },
  { name: 'sleeves-select', jump: '02', steps: [{ key: 'KeyL' }, { key: 'KeyL' }] },
  { name: 'palette', jump: '01', steps: [{ key: 'Shift+Semicolon' }] },
  { name: 'palette-query', jump: '01', steps: [{ key: 'Shift+Semicolon' }, { type: 'portra' }] },
  { name: 'roll-date-picker', jump: '04', steps: [{ click: '#roll-from' }] },
  { name: 'roll-stock-picker', jump: '04', steps: [{ click: 'input[placeholder="Search film stocks…"]' }] },
  { name: 'roll-delete-variant', jump: '04', steps: [{ key: 'KeyJ' }, { key: 'Backspace' }] },
  { name: 'roll-remove', jump: '04', steps: [{ click: 'button', text: 'Remove from library…' }] },
  { name: 'import-folder', jump: '05', steps: [{ key: 'Enter' }] },
  { name: 'import-roll', jump: '05', steps: [{ key: 'Enter' }, { key: 'Enter' }, { key: 'KeyJ' }] },
  { name: 'import-metadata', jump: '05', steps: [{ key: 'Enter' }, { key: 'Enter' }, { key: 'Enter' }] },
  {
    name: 'import-setup-none',
    jump: '05',
    steps: [{ key: 'Enter' }, { key: 'Enter' }, { key: 'Enter' }, { key: 'Enter' }, { key: 'KeyK' }],
  },
  {
    name: 'import-progress',
    jump: '05',
    steps: [{ key: 'Enter' }, { key: 'Enter' }, { key: 'Enter' }, { key: 'Enter' }, { key: 'Enter' }, { wait: 5000 }],
  },
  // FR-IMP-09, which the prototype hasn't: a folder imported before. The
  // folder picker's third is CineStill's, with its settings; in the library,
  // or removed from it first.
  { name: 'import-settings-library', jump: '05', app: true, steps: [...CINESTILL, { key: 'Enter' }] },
  { name: 'import-settings-notice', jump: '01', app: true, steps: [...REMOVED, { key: 'Control+KeyI' }, ...CINESTILL] },
  {
    name: 'import-settings-saved',
    jump: '01',
    app: true,
    steps: [...REMOVED, { key: 'Control+KeyI' }, ...CINESTILL, { key: 'Enter' }],
  },
  {
    name: 'import-settings-start-over',
    jump: '01',
    app: true,
    steps: [
      ...REMOVED,
      { key: 'Control+KeyI' },
      ...CINESTILL,
      { key: 'Enter' },
      { key: 'KeyS' },
      ...[1, 2].map(() => ENTER),
    ],
  },
];

const browser = await chromium.launch({ channel: 'chrome', headless: true });
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
page.on('pageerror', (e) => console.log('pageerror:', e.message.slice(0, 200)));

for (const sc of SCENARIOS) {
  if (only && !only.includes(sc.name)) continue;
  if (sc.app && target !== 'app') continue;
  // A fresh page per scenario so earlier steps never leak into the next.
  await openJump(page, target, sc.jump);
  for (const st of sc.steps) {
    // `app`: a step only the app needs (the prototype always shows its filters).
    if (st.app && target !== 'app') continue;
    if (st.key) await page.keyboard.press(st.key);
    if (st.click)
      await page
        .locator(st.click, st.text ? { hasText: st.text } : {})
        .first()
        .click();
    if (st.type) await page.keyboard.type(st.type, { delay: 20 });
    await page.waitForTimeout(st.wait ?? 250);
  }
  await page.mouse.move(1439, 600);
  await settle(page);
  await page.screenshot({ path: `${out}/${sc.name}.png` });
  console.log(`${out}/${sc.name}.png`);
}
await browser.close();
