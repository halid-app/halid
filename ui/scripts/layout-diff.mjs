// Compare element boxes between the prototype and the app in one
// design-review state (scripts/jumps.mjs), to pinpoint layout offsets that a pixel diff only shows as smears.
//   node scripts/layout-diff.mjs 01 [--steps KeyJ,Enter]
import { chromium } from '@playwright/test';
import { openJump } from './jumps.mjs';

const [jump = '01', ...rest] = process.argv.slice(2);
const si = rest.indexOf('--steps');
const steps = si >= 0 ? rest[si + 1].split(',') : [];

async function boxes(target) {
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  const p = await b.newPage({ viewport: { width: 1440, height: 900 } });
  await openJump(p, target, jump);
  for (const k of steps) {
    await p.keyboard.press(k);
    await p.waitForTimeout(200);
  }
  await p.mouse.move(1439, 600);
  const out = await p.evaluate(() => {
    const els = [...document.querySelectorAll('button, input, select, textarea, [data-component]')].filter((e) => {
      const r = e.getBoundingClientRect();
      return (
        r.width > 0 && r.height > 0 && !e.closest('[data-component="ScreenNav"]') && !/SCREENS/.test(e.textContent)
      );
    });
    const count = {};
    return els.map((e) => {
      const key = `${e.getAttribute('data-component') ?? e.tagName.toLowerCase()}:${(e.getAttribute('placeholder') ?? e.textContent ?? '').trim().slice(0, 24)}`;
      count[key] = (count[key] ?? 0) + 1;
      const r = e.getBoundingClientRect();
      return { key: `${key}#${count[key]}`, x: r.x, y: r.y, w: r.width, h: r.height };
    });
  });
  await b.close();
  return out;
}

const [proto, app] = await Promise.all([boxes('proto'), boxes('app')]);
const appByKey = new Map(app.map((e) => [e.key, e]));
let shown = 0;
for (const e of proto) {
  const a = appByKey.get(e.key);
  if (!a) continue;
  const d = ['x', 'y', 'w', 'h'].map((k) => a[k] - e[k]);
  if (d.some((v) => Math.abs(v) > 0.5) && shown++ < 40)
    console.log(
      `${e.key.padEnd(48)} dx=${d[0].toFixed(1)} dy=${d[1].toFixed(1)} dw=${d[2].toFixed(1)} dh=${d[3].toFixed(1)}`,
    );
}
const missing = proto.filter((e) => !appByKey.has(e.key)).map((e) => e.key);
console.log(`${shown} differing boxes; ${missing.length} prototype elements not matched by key`);
if (missing.length) console.log('unmatched:', missing.slice(0, 25).join(' | '));
