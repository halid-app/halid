// The 13 design-review states at a fixed viewport: shots.mjs proto|app [--only 06,07] into .shots/.
import { chromium } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { fileName, JUMPS, openJump, settle } from './jumps.mjs';

const args = process.argv.slice(2);
const target = args[0] === 'proto' ? 'proto' : 'app';
const oi = args.indexOf('--only');
const only = oi >= 0 ? args[oi + 1].split(',') : null;
const out = `.shots/${target}`;
mkdirSync(out, { recursive: true });

const browser = await chromium.launch({ channel: 'chrome', headless: true });
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
page.on('pageerror', (e) => console.log('pageerror:', e.message.slice(0, 300)));

for (const [n, label] of JUMPS) {
  if (only && !only.includes(n)) continue;
  await openJump(page, target, n);
  await settle(page);
  const file = `${out}/${fileName(n, label)}`;
  await page.screenshot({ path: file });
  console.log(file);
}
await browser.close();
