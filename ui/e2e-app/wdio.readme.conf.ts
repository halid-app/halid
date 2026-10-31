// The README's screenshots and its walkthrough, taken from the real app on
// rolls of real negatives (readme.shots.ts, docs/building.md).
//
//   npm run app:build:e2e     the app with its embedded WebDriver server
//   HALID_SHOTS_PHOTOS=<folder holding the rolls> npm run readme:shots
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

// Made once, by the launcher; its worker inherits it. A library of its own, so the shots show this roll alone.
if (!process.env.HALID_DIR) {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), 'fc-readme-'));
  process.env.FC_E2E_WORK = work;
  process.env.HALID_DIR = path.join(work, 'app');
}

const { config: base } = await import('./wdio.conf');

export const config: WebdriverIO.Config = { ...base, specs: ['./readme.shots.ts'] };
