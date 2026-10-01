// Pixel-diff the app's screenshots against the prototype's.
//   node scripts/diff.mjs            compare .shots/app/* with .shots/proto/*
//   node scripts/diff.mjs 06 07      only these screens
// Writes .shots/diff/<name>.png: the prototype dimmed, with differing pixels
// in magenta, and prints the share of pixels that differ per screen.
import { chromium } from '@playwright/test';
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';

const argv = process.argv.slice(2);
const dirArg = argv.indexOf('--dir');
// `--dir scenarios` compares .shots/scenarios-app with .shots/scenarios-proto.
const [appDir, protoDir, diffDir] =
  dirArg >= 0
    ? [`.shots/${argv[dirArg + 1]}-app`, `.shots/${argv[dirArg + 1]}-proto`, `.shots/${argv[dirArg + 1]}-diff`]
    : ['.shots/app', '.shots/proto', '.shots/diff'];
const only = argv.filter((a, i) => a !== '--dir' && argv[i - 1] !== '--dir');
const files = readdirSync(protoDir).filter(
  (f) => f.endsWith('.png') && (!only.length || only.some((o) => f.startsWith(o))),
);
mkdirSync(diffDir, { recursive: true });

const browser = await chromium.launch({ channel: 'chrome', headless: true });
const page = await browser.newPage();
for (const f of files) {
  let app;
  try {
    app = readFileSync(`${appDir}/${f}`).toString('base64');
  } catch {
    console.log(`${f}: missing in ${appDir}`);
    continue;
  }
  const proto = readFileSync(`${protoDir}/${f}`).toString('base64');
  const res = await page.evaluate(
    async ({ a, b }) => {
      const load = (src) =>
        new Promise((r) => {
          const i = new Image();
          i.onload = () => r(i);
          i.src = src;
        });
      const [ia, ib] = await Promise.all([load(`data:image/png;base64,${a}`), load(`data:image/png;base64,${b}`)]);
      const w = Math.min(ia.width, ib.width),
        h = Math.min(ia.height, ib.height);
      const ctx = (img) => {
        const c = new OffscreenCanvas(w, h);
        const x = c.getContext('2d');
        x.drawImage(img, 0, 0);
        return x.getImageData(0, 0, w, h);
      };
      const da = ctx(ia).data,
        db = ctx(ib).data;
      const out = new OffscreenCanvas(w, h),
        ox = out.getContext('2d'),
        od = ox.createImageData(w, h);
      let diff = 0;
      for (let p = 0; p < da.length; p += 4) {
        const d = Math.abs(da[p] - db[p]) + Math.abs(da[p + 1] - db[p + 1]) + Math.abs(da[p + 2] - db[p + 2]);
        if (d > 48) {
          diff++;
          od.data[p] = 255;
          od.data[p + 1] = 0;
          od.data[p + 2] = 255;
        } else {
          od.data[p] = db[p] * 0.35;
          od.data[p + 1] = db[p + 1] * 0.35;
          od.data[p + 2] = db[p + 2] * 0.35;
        }
        od.data[p + 3] = 255;
      }
      ox.putImageData(od, 0, 0);
      const blob = await out.convertToBlob({ type: 'image/png' });
      const buf = new Uint8Array(await blob.arrayBuffer());
      let bin = '';
      for (const x of buf) bin += String.fromCharCode(x);
      return { pct: (diff / (w * h)) * 100, png: btoa(bin) };
    },
    { a: app, b: proto },
  );
  writeFileSync(`${diffDir}/${f}`, Buffer.from(res.png, 'base64'));
  console.log(`${f}: ${res.pct.toFixed(2)}% of pixels differ`);
}
await browser.close();
