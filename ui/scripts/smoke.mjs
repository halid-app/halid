// A bundle's smoke check: it starts on a scratch library, stays up and quits (`xvfb-run -a` on Linux).
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const exe = process.argv[2];
if (!exe || !existsSync(exe)) throw new Error(`usage: smoke.mjs <the app's executable> (not found: ${exe})`);

// Never the user's library.
const library = mkdtempSync(path.join(os.tmpdir(), 'fc-smoke-'));
const app = spawn(exe, [], { env: { ...process.env, HALID_DIR: library }, stdio: 'inherit' });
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
