// The updater end to end (NFR-DIST-02), on macOS: an older build finds the
// newer one on a local server, refuses its update signed with another key or
// tampered with, and installs it signed, starting again as it. Throwaway keys,
// never the release's (scripts/build-update-e2e.mjs).
//
//   npm run app:build:update   the two builds and their updates
//   npm run e2e:app:update     this
import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const built = path.resolve(import.meta.dirname, '../../target/update-e2e');

// Made once, by the launcher; its worker inherits them. A copy of the old app,
// as the update replaces it: on a path with no symlink in it (macOS's temporary
// folder is under one), or the updater won't replace it.
if (!process.env.HALID_DIR) {
  const work = fs.mkdtempSync(path.join(fs.realpathSync(os.tmpdir()), 'fc-update-'));
  process.env.FC_E2E_WORK = work;
  execFileSync('ditto', [path.join(built, 'old/Halid.app'), path.join(work, 'Halid.app')]);
  process.env.FC_E2E_APP = path.join(work, 'Halid.app/Contents/MacOS/halid-app');
  process.env.FC_UPDATE_SERVER = path.join(built, 'server');
  process.env.HALID_DIR = path.join(work, 'app');
  // A returning user, updates off (the default), and the version that ran last its own.
  const preferences = path.join(process.env.HALID_DIR, 'config', 'preferences.json');
  fs.mkdirSync(path.dirname(preferences), { recursive: true });
  fs.writeFileSync(
    preferences,
    JSON.stringify({ schemaVersion: 2, preferences: { welcomeSeen: true, lastVersion: '0.0.1' } }),
  );
}

const { config: base } = await import('./wdio.conf');

export const config: WebdriverIO.Config = {
  ...base,
  specs: ['./update.e2e.ts'],
  // The app the update started again, which the service didn't: once its session has ended.
  afterSession() {
    spawnSync('pkill', ['-f', process.env.FC_E2E_APP!]);
  },
};
