// The real-app tests (§12): the app itself, on a scratch library, its saved state read from disk.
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

// A returning user, as the welcome (FR-HELP-01) would cover the pages; a later app migrates schema 2.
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
