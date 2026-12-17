// The updater end to end (NFR-DIST-02): an update installs only when its signature holds.
import { browser, expect } from '@wdio/globals';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { press } from './app';

const served = process.env.FC_UPDATE_SERVER!;
const app = path.resolve(process.env.FC_E2E_APP!, '../../..');
const signed = JSON.parse(fs.readFileSync(path.join(served, 'signed/latest.json'), 'utf8'));
const version: string = signed.version;
const port = Number(new URL(signed.platforms['darwin-aarch64'].url).port);

/** The release the server's `latest.json` is: one of build-update-e2e.mjs's. */
let release = 'signed';
const asked: string[] = [];
const server = http.createServer((req, res) => {
  asked.push(req.url!);
  const file = path.join(served, req.url === '/latest.json' ? `${release}/latest.json` : decodeURIComponent(req.url!));
  if (!file.startsWith(served) || !fs.existsSync(file)) return void res.writeHead(404).end();
  res.writeHead(200).end(fs.readFileSync(file));
});

const running = async () =>
  ((await browser.execute(() => window.__TAURI_INTERNALS__.invoke('app_info'))) as { version: string }).version;
const bundled = () =>
  execFileSync('plutil', ['-extract', 'CFBundleShortVersionString', 'raw', `${app}/Contents/Info.plist`])
    .toString()
    .trim();

/** What the status line says now: a message stays until the next, so a test looks for its own words. */
const said = async () => {
  const t = browser.$('[data-component="StatusLine"]');
  return (await t.isExisting()) ? t.getText() : '';
};

/** Help → Check for updates…, and the update it offers, installed. */
async function checkAndInstall() {
  await press('F1');
  await browser.$('[data-component="HelpSheet"]').waitForExist();
  const check = browser.$('[data-component="HelpSheet"] [data-command="updates.check"]');
  for (let i = 0; i < 30 && (await check.getAttribute('aria-selected')) !== 'true'; i++) await press('ArrowDown');
  await press('Enter');
  const dialog = browser.$('[data-component="UpdateDialog"]');
  await browser.waitUntil(async () => (await dialog.isExisting()) || (await said()).includes('Couldn’t look'));
  // A check that couldn't look says why.
  expect(await said()).not.toContain('Couldn’t look');
  expect(await dialog.getText()).toContain(`Halid ${version} is out`);
  // When it looked, kept in a new library too.
  expect(fs.existsSync(path.join(process.env.HALID_DIR!, 'data/updates.json'))).toBe(true);
  await press('Enter');
}

/** Refused, for `why`: Help says so, and the old app goes on, its bundle as it was. */
async function refused(why: string) {
  await browser.waitUntil(async () => (await said()).includes(`Couldn’t install the update: ${why}`), {
    timeout: 60_000,
    timeoutMsg: `not refused for "${why}"`,
  });
  expect(await running()).toBe('0.0.1');
  expect(bundled()).toBe('0.0.1');
  if (await browser.$('[data-component="UpdateDialog"]').isExisting()) await press('Escape');
}

describe('Updates', () => {
  before(async () => {
    await new Promise<void>((ok) => server.listen(port, '127.0.0.1', ok));
    await browser.waitUntil(async () => (await running().catch(() => '')) === '0.0.1', { timeout: 60_000 });
  });
  after(() => void server.close());

  it('makes no request while Check for updates is off', async () => {
    await new Promise((r) => setTimeout(r, 5_000));
    expect(asked).toEqual([]);
  });

  it('refuses an update signed with another key', async () => {
    release = 'other-key';
    await checkAndInstall();
    await refused('The signature was created with a different key than the one provided');
  });

  it('refuses an update whose bundle was changed after it was signed', async () => {
    release = 'tampered';
    await checkAndInstall();
    await refused('The signature verification failed');
  });

  it('installs a signed update downloaded while open, and starts again as it', async () => {
    release = 'signed';
    // As a look while open does: the install then uses the bundle downloaded.
    await browser.execute(async () => {
      await window.__TAURI_INTERNALS__.invoke('check_update', { force: true });
      await window.__TAURI_INTERNALS__.invoke('download_update');
    });
    await checkAndInstall();
    // The new app's WebDriver comes up on the old one's port: it has the old one's environment.
    await browser.waitUntil(
      () =>
        running().then(
          () => false,
          () => true,
        ),
      {
        timeout: 60_000,
        timeoutMsg: 'the old app never went',
      },
    );
    const status = `http://127.0.0.1:${browser.options.port ?? 4445}/status`;
    await browser.waitUntil(async () => (await fetch(status).catch(() => null))?.ok ?? false, {
      timeout: 60_000,
      timeoutMsg: 'it never started again',
    });
    await browser.reloadSession();
    await browser.waitUntil(async () => (await running().catch(() => '')) === version, {
      timeoutMsg: `it didn't start again as ${version}`,
    });
    expect(bundled()).toBe(version);
    // Each once: Help's check kept the download, and the install used it.
    expect(asked.filter((u) => u.endsWith('.tar.gz'))).toEqual([
      '/other-key/Halid.app.tar.gz',
      '/tampered/Halid.app.tar.gz',
      '/signed/Halid.app.tar.gz',
    ]);
  });
});
