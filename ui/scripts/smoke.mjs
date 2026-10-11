// A bundle's smoke check (#117): its app starts on a scratch library and
// stays up, then quits. A release build has no WebDriver server, so what the
// window does (the library, an import, an export) is the real-app tests'
// (the `e2e` build of the same sources, ui/e2e-app).
//   node scripts/smoke.mjs <the app's executable>
// On Linux, under a display: `xvfb-run -a node scripts/smoke.mjs …`.
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const exe = process.argv[2];
if (!exe || !existsSync(exe)) throw new Error(`usage: smoke.mjs <the app's executable> (not found: ${exe})`);

// Never the user's library.
const library = mkdtempSync(path.join(os.tmpdir(), 'fc-smoke-'));
const app = spawn(exe, [], { env: { ...process.env, FILM_CONVERTER_DIR: library }, stdio: 'inherit' });
let exited = null;
app.on('exit', (code, signal) => (exited = { code, signal }));

await new Promise((r) => setTimeout(r, 10_000));
const ok = !exited;
app.kill();
await new Promise((r) => setTimeout(r, 1_000));
rmSync(library, { recursive: true, force: true });
if (!ok) {
  console.error(`smoke: ${path.basename(exe)} quit within 10 s of starting (${JSON.stringify(exited)})`);
  process.exit(1);
}
console.log(`smoke: ${path.basename(exe)} started and stayed up`);
