// The real-app tests (SPEC §12): the desktop app itself, driven by key
// events through WebdriverIO, with its saved state read back from disk.
//
//   npm run app:build:e2e     the app's e2e build (its WebDriver server, but on Windows)
//   npm run e2e:app           these tests (they make their fixture with halid-cli;
//                             on Windows, the service installs tauri-driver with cargo)
//
// The app runs once for the whole run, on a scratch library
// (HALID_DIR); the persistence test kills it and starts it again.
import type { TauriCapabilities } from '@wdio/tauri-service';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { SevereServiceError } from 'webdriverio';
import { APP_ARGS, DRIVER, PORT, portHolder } from './driver';

const root = path.resolve(import.meta.dirname, '../..');
const exe = process.platform === 'win32' ? '.exe' : '';
process.env.FC_E2E_APP ??= path.join(root, 'target/e2e/release', `halid-app${exe}`);
const cli = process.env.FC_E2E_CLI ?? path.join(root, 'target/release', `halid${exe}`);

// Made once, by the launcher; its workers inherit them.
if (!process.env.HALID_DIR) {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), 'fc-e2e-'));
  process.env.FC_E2E_WORK = work;
  process.env.HALID_DIR = path.join(work, 'app');
  process.env.FC_E2E_FIXTURE = path.join(work, 'fixture');
  // A whole roll of synthetic negatives and its flat-field (SPEC §12).
  execFileSync(cli, [
    'golden',
    'synth',
    '--out',
    process.env.FC_E2E_FIXTURE,
    '--frames',
    '36',
    '--width',
    '1200',
    '--height',
    '800',
  ]);
}

// A returning user: the first-run welcome (FR-HELP-01) would cover the pages the
// tests drive. (Schema version 2: a later app migrates it.)
const preferences = path.join(process.env.HALID_DIR, 'config', 'preferences.json');
if (!fs.existsSync(preferences)) {
  fs.mkdirSync(path.dirname(preferences), { recursive: true });
  fs.writeFileSync(preferences, JSON.stringify({ schemaVersion: 2, preferences: { welcomeSeen: true } }));
}

const tauri: TauriCapabilities = {
  browserName: 'tauri',
  'tauri:options': { application: process.env.FC_E2E_APP, args: APP_ARGS },
};

export const config: WebdriverIO.Config = {
  runner: 'local',
  // The persistence test and the start last: each leaves the app it relaunched.
  specs: [
    './keyboard.e2e.ts',
    './gpu.e2e.ts',
    './edit.e2e.ts',
    './relink.e2e.ts',
    './export.e2e.ts',
    './display.e2e.ts',
    './import-setup.e2e.ts',
    './help.e2e.ts',
    './import.e2e.ts',
    './persistence.e2e.ts',
    './start.e2e.ts',
  ],
  maxInstances: 1,
  capabilities: [tauri],
  services: [
    [
      '@wdio/tauri-service',
      {
        driverProvider: DRIVER,
        embeddedPort: PORT,
        autoInstallTauriDriver: true,
        captureBackendLogs: true,
        appArgs: APP_ARGS,
      },
    ],
  ],
  // Before the service starts the app (AGENTS.md, "Ports").
  async onPrepare() {
    const holder = DRIVER === 'embedded' ? await portHolder(PORT) : null;
    if (holder)
      throw new SevereServiceError(
        `WebDriver's port ${PORT} is taken, by ${holder}. This run would drive that app instead of its own: ` +
          `quit it, or set TAURI_WEBDRIVER_PORT to a port of your own.`,
      );
  },
  framework: 'mocha',
  reporters: ['spec'],
  mochaOpts: { timeout: 120_000 },
  logLevel: 'warn',
  waitforTimeout: 20_000,
  // The scratch library and fixture this run made go when it passes; a failed run keeps them to look at.
  onComplete(exitCode) {
    const work = process.env.FC_E2E_WORK;
    if (exitCode === 0 && work) fs.rmSync(work, { recursive: true, force: true });
  },
};
