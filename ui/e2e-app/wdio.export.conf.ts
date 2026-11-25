// NFR-PERF-05 and FR-EXP-05 on the real app: a roll of RAW files
// (36 copies of `FC_PERF_RAW`) exported whole at full resolution, and
// Edit's keys while it runs. Report-only: the numbers go in
// docs/performance.md. `FC_PERF_RAW` is a frame with a picture, from
// mid-roll: the analysis skips a roll of leader or blank frames whole,
// and it never gets roll levels.
//
//   npm run app:build:e2e
//   FC_PERF_RAW=path/to/24mp.NEF npm run e2e:app:export
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const raw = process.env.FC_PERF_RAW;
if (!raw) throw new Error('FC_PERF_RAW: a RAW file to make the roll of');

// Made once, by the launcher; its worker inherits them. (The keyboard tests' config then makes no fixture.)
if (!process.env.HALID_DIR) {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), 'fc-export-perf-'));
  process.env.FC_E2E_WORK = work;
  const roll = path.join(work, 'roll');
  fs.mkdirSync(roll);
  const ext = path.extname(raw);
  for (let i = 1; i <= 36; i++) fs.copyFileSync(raw, path.join(roll, `DSC_${String(i).padStart(4, '0')}${ext}`));
  process.env.HALID_DIR = path.join(work, 'app');
  process.env.FC_PERF_ROLL = roll;
}

const { config: base } = await import('./wdio.conf');

export const config: WebdriverIO.Config = { ...base, specs: ['./export.perf.ts'] };
