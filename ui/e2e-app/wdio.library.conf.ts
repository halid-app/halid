// NFR-PERF-08 on the real app (#46): a library of 500 rolls, made by
// `fc-cli golden library`, opened and scrolled in both views. Report-only:
// the numbers go in docs/performance.md.
//
//   npm run app:build:e2e     the app with its embedded WebDriver server
//   npm run e2e:app:library   this
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '../..');
const exe = process.platform === 'win32' ? '.exe' : '';
const cli = process.env.FC_E2E_CLI ?? path.join(root, 'target/release', `fc-cli${exe}`);

// Made once, by the launcher; its worker inherits it. (The keyboard tests' config then makes no fixture.)
if (!process.env.FILM_CONVERTER_DIR) {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), 'fc-library-'));
  process.env.FC_E2E_WORK = work;
  execFileSync(cli, ['golden', 'library', '--out', work, '--rolls', '500'], { stdio: 'inherit' });
  process.env.FILM_CONVERTER_DIR = path.join(work, 'app');
}

const { config: base } = await import('./wdio.conf');

export const config: WebdriverIO.Config = { ...base, specs: ['./library.perf.ts'] };
