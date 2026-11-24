// Builds what the updater's end-to-end test (e2e-app/update.e2e.ts,
// NFR-DIST-02) installs from, with throwaway keys, never the release's:
//
// - an older app, 0.0.1, that looks for updates on a local server;
// - the newer one, at the workspace's version, its update signed as a
//   release signs it (`tauri build` with app/tauri.updater.conf.json);
// - three manifests from ui/scripts/update-manifest.mjs, as the release
//   makes it: the update as signed, signed with another key, and tampered.
//
// Both are `e2e` builds (their WebDriver server) in their own target folder.
// The keys are made in a temporary folder and deleted once they've signed.
// macOS for now: its update is the .app.tar.gz the old app's bundle is
// replaced with.
//   npm run app:build:update   ->  ../target/update-e2e/{old/Halid.app,server/}
import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

if (process.platform !== 'darwin') throw new Error('the updater end-to-end test runs on macOS only, for now');

const root = (p) => fileURLToPath(new URL(`../../${p}`, import.meta.url));
const out = root('target/update-e2e');
const bundle = path.join(out, 'release/bundle/macos');
const server = path.join(out, 'server');
/** The port the test's server listens on: the manifests' URLs carry it to the test. */
const PORT = 4471;
const OLD = '0.0.1';
const version = JSON.parse(readFileSync(root('ui/package.json'), 'utf8')).version;
const PASSWORD = 'throwaway';

const tauri = (args, env) =>
  execFileSync(process.execPath, [root('ui/scripts/tauri.mjs'), ...args], {
    stdio: 'inherit',
    env: { ...process.env, CARGO_TARGET_DIR: out, ...env },
  });
// Never the release's key, even when the shell has it.
const unsigned = { TAURI_SIGNING_PRIVATE_KEY: '', TAURI_SIGNING_PRIVATE_KEY_PASSWORD: '' };
const signedWith = (key) => ({ TAURI_SIGNING_PRIVATE_KEY: key, TAURI_SIGNING_PRIVATE_KEY_PASSWORD: PASSWORD });

const keys = mkdtempSync(path.join(os.tmpdir(), 'halid-update-keys-'));
try {
  const key = (name) => {
    const file = path.join(keys, `${name}.key`);
    tauri(['signer', 'generate', '--ci', '-p', PASSWORD, '-w', file], unsigned);
    return { secret: readFileSync(file, 'utf8'), public: readFileSync(`${file}.pub`, 'utf8') };
  };
  const [good, other] = [key('good'), key('other')];

  // Both look at the local server, and trust only the good key.
  const config = path.join(keys, 'update-e2e.conf.json');
  const overlay = (v) =>
    writeFileSync(
      config,
      JSON.stringify({
        version: v,
        plugins: {
          updater: {
            pubkey: good.public.trim(),
            endpoints: [`http://127.0.0.1:${PORT}/latest.json`],
            dangerousInsecureTransportProtocol: true,
          },
        },
      }),
    );
  const build = (extra, env) =>
    tauri(
      [
        'build',
        '--features',
        'e2e',
        '--bundles',
        'app',
        '--config',
        root('app/tauri.e2e.conf.json'),
        ...extra,
        '--config',
        config,
      ],
      env,
    );

  overlay(OLD);
  build([], unsigned);
  rmSync(path.join(out, 'old'), { recursive: true, force: true });
  execFileSync('ditto', [path.join(bundle, 'Halid.app'), path.join(out, 'old/Halid.app')]);

  overlay(version);
  build(['--config', root('app/tauri.updater.conf.json')], signedWith(good.secret));

  // One folder per manifest: each a release's files, as update-manifest.mjs reads them.
  rmSync(server, { recursive: true, force: true });
  const release = (name, sign) => {
    const dist = path.join(server, name);
    mkdirSync(dist, { recursive: true });
    for (const f of ['Halid.app.tar.gz', 'Halid.app.tar.gz.sig']) cpSync(path.join(bundle, f), path.join(dist, f));
    sign?.(dist);
    execFileSync(process.execPath, [root('ui/scripts/update-manifest.mjs'), version, `v${version}`, dist]);
    // The release's URL, served here instead.
    const manifest = path.join(dist, 'latest.json');
    writeFileSync(
      manifest,
      readFileSync(manifest, 'utf8').replaceAll(
        `https://github.com/halid-app/halid/releases/download/v${version}/`,
        `http://127.0.0.1:${PORT}/${name}/`,
      ),
    );
  };
  release('signed');
  release('other-key', (dist) =>
    tauri(['signer', 'sign', '--app-version', version, path.join(dist, 'Halid.app.tar.gz')], signedWith(other.secret)),
  );
  release('tampered', (dist) =>
    writeFileSync(path.join(dist, 'Halid.app.tar.gz'), Buffer.from('tampered'), { flag: 'a' }),
  );
  console.log(`update-e2e: Halid ${OLD} in ${path.join(out, 'old')}, its update to ${version} in ${server}`);
} finally {
  rmSync(keys, { recursive: true, force: true });
}
