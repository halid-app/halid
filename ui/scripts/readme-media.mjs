// The README's pictures (docs/images), from what e2e-app/readme.shots.ts
// took: each screenshot framed, its corners rounded and a shadow under it,
// and the walkthrough's frames with the keys pressed on each, made into an
// animated WebP. Needs libwebp's cwebp and img2webp (`brew install webp`).
//
//   node scripts/readme-media.mjs [<shots folder>]
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';

const shots = path.resolve(process.argv[2] ?? path.join(os.tmpdir(), 'halid-readme-shots'));
const images = fileURLToPath(new URL('../../docs/images/', import.meta.url));
const framed = fs.mkdtempSync(path.join(os.tmpdir(), 'halid-readme-framed-'));

for (const tool of ['cwebp', 'img2webp']) {
  try {
    execFileSync(tool, ['-version'], { stdio: 'ignore' });
  } catch {
    console.error(`${tool} isn't installed: brew install webp (or your system's libwebp tools)`);
    process.exit(1);
  }
}

/** A screenshot in a window frame, `width` pixels wide with its shadow, and the keys pressed over it. */
function page(file, width, keys) {
  // Everything scales with the picture, so a 2× still and the loop look alike.
  const u = width / 100;
  const caption = keys
    ? `<div class="keys">${keys.label ? `<kbd>${keys.label}</kbd>` : ''}<span>${keys.caption}</span></div>`
    : '';
  return `<!doctype html><meta charset="utf-8"><style>
    html, body { margin: 0; background: transparent; }
    #shot { display: inline-block; padding: ${2.4 * u}px ${2.4 * u}px ${3.2 * u}px; }
    .window { position: relative; border-radius: ${0.9 * u}px; overflow: hidden;
      box-shadow: 0 ${0.8 * u}px ${2.4 * u}px rgba(0, 0, 0, 0.35), 0 0 0 1px rgba(255, 255, 255, 0.08); }
    .window img { display: block; width: ${width - 4.8 * u}px; }
    .keys { position: absolute; left: 50%; bottom: 8.5%; transform: translateX(-50%); display: flex; align-items: center;
      gap: ${0.8 * u}px; padding: ${0.7 * u}px ${1.3 * u}px; border-radius: ${0.8 * u}px; white-space: nowrap;
      background: rgba(18, 18, 18, 0.92); box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.14), 0 ${0.4 * u}px ${1.6 * u}px rgba(0, 0, 0, 0.5);
      font: 500 ${1.55 * u}px/1 -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; color: #e6e6e3; }
    kbd { font: 600 ${1.4 * u}px/1 ui-monospace, Menlo, monospace; color: #fff; padding: ${0.45 * u}px ${0.7 * u}px;
      border-radius: ${0.45 * u}px; background: #2a2a2a; box-shadow: inset 0 -${0.15 * u}px 0 #000, 0 0 0 1px #4a4a4a; }
  </style><div id="shot"><div class="window"><img src="${file}">${caption}</div></div>`;
}

const browser = await chromium.launch({ channel: 'chrome' });
const tab = await browser.newPage();

/** Render `file` framed into `out` (PNG), with the keys if given. */
async function frame(file, width, out, keys) {
  // From a file, so the page may load the screenshot beside it.
  const html = path.join(framed, 'page.html');
  fs.writeFileSync(html, page(`file://${path.join(shots, file)}`, width, keys));
  await tab.goto(`file://${html}`);
  await tab.locator('img').evaluate((img) => img.decode());
  await tab.locator('#shot').screenshot({ path: out, omitBackground: true });
}

fs.mkdirSync(images, { recursive: true });
const manifests = fs.readdirSync(shots).filter((f) => f.endsWith('.json'));
for (const m of manifests) {
  const shot = JSON.parse(fs.readFileSync(path.join(shots, m), 'utf8'));
  const out = path.join(images, `${shot.name}.webp`);
  if (shot.kind === 'still') {
    const png = path.join(framed, `${shot.name}.png`);
    await frame(shot.file, shot.width, png);
    execFileSync('cwebp', ['-quiet', '-q', '90', '-alpha_q', '100', '-m', '6', '-sharp_yuv', png, '-o', out]);
  } else {
    const args = ['-loop', '0', '-lossy', '-q', '82', '-m', '6'];
    for (const [i, f] of shot.frames.entries()) {
      const png = path.join(framed, `${shot.name}-${String(i).padStart(2, '0')}.png`);
      await frame(f.file, shot.width, png, f);
      args.push('-d', String(f.hold), png);
    }
    execFileSync('img2webp', [...args, '-o', out]);
  }
  console.log(`${path.relative(process.cwd(), out)}  ${(fs.statSync(out).size / 1024).toFixed(0)} KB`);
}
await browser.close();
fs.rmSync(framed, { recursive: true, force: true });
