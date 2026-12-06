// NFR-REL-03: a start that can't read one of the app's own files says why in the window.
import { browser, expect } from '@wdio/globals';
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { crash, logText, relaunch } from './app';
import { APP_ARGS } from './driver';

describe('a start on a file it can’t read', function () {
  this.timeout(5 * 60_000);

  it('says which, and what to do, and changes nothing', async () => {
    const file = path.join(process.env.HALID_DIR!, 'config', 'preferences.json');
    const was = fs.readFileSync(file);
    await crash();
    const newer = JSON.stringify({ schemaVersion: 99, preferences: {} });
    fs.writeFileSync(file, newer);
    try {
      await relaunch();
      const page = browser.$('[data-component="FailurePage"]');
      await expect(page).toHaveText(expect.stringContaining('Halid couldn’t start'));
      await expect(page).toHaveText(
        expect.stringContaining('preferences.json was saved by a newer version of Halid, and this one can’t read it.'),
      );
      await expect(page).toHaveText(expect.stringContaining(file));
      await expect(browser.$('button=Quit')).toBeExisting();
      expect(fs.readFileSync(file, 'utf8')).toBe(newer);
      expect(logText()).toMatch(/Halid couldn't start: .*preferences\.json: schemaVersion 99 is newer/);
    } finally {
      // The specs after this one start the app on the same library.
      fs.writeFileSync(file, was);
    }
  });

  // The other copy is a process holding the library's lock with flock(2), as the app does.
  it('says Halid is already open while another copy holds the library', async function () {
    if (process.platform === 'win32') this.skip();
    const lock = path.join(process.env.HALID_DIR!, 'data', 'halid.lock');
    await crash();
    const hold =
      'import fcntl, sys, time\nf = open(sys.argv[1], "a")\nfcntl.flock(f, fcntl.LOCK_EX)\nprint("held", flush=True)\ntime.sleep(600)';
    const other = spawn('python3', ['-c', hold, lock], { stdio: ['ignore', 'pipe', 'inherit'] });
    try {
      await new Promise((held) => other.stdout.once('data', held));
      await relaunch();
      const page = browser.$('[data-component="FailurePage"]');
      await expect(page).toHaveText(expect.stringContaining('Halid is already open'));
      await expect(page).toHaveText(expect.stringContaining('quit this one, and go on in the other'));
      expect(logText()).toMatch(/Halid couldn't start: .*another copy of Halid has this library open/);
    } finally {
      other.kill();
    }
  });
});

// Where the user's library is, on each system.
const HOME_VARS = [
  'HOME',
  'APPDATA',
  'LOCALAPPDATA',
  'XDG_DATA_HOME',
  'XDG_CONFIG_HOME',
  'XDG_CACHE_HOME',
  'XDG_STATE_HOME',
];

// macOS reopens a crashed test build with none of the tests' environment: it must not reach the user's library (#705).
describe('a test build', () => {
  it('starts only on a library of its own', async () => {
    const home = fs.mkdtempSync(path.join(os.tmpdir(), 'fc-e2e-home-'));
    // A port no test uses, should it start anyway.
    const env: NodeJS.ProcessEnv = { ...process.env, TAURI_WEBDRIVER_PORT: '0' };
    for (const v of HOME_VARS) env[v] = home;
    delete env.HALID_DIR;
    const app = spawn(process.env.FC_E2E_APP!, APP_ARGS, { env, stdio: 'ignore' });
    try {
      await browser.waitUntil(() => app.exitCode !== null, { timeout: 30_000, timeoutMsg: 'it started' });
      expect(app.exitCode).toBe(2);
      expect(fs.readdirSync(home)).toEqual([]);
    } finally {
      app.kill('SIGKILL');
      fs.rmSync(home, { recursive: true, force: true });
    }
  });
});
