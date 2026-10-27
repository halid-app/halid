// Builds the desktop app's bundles (#117, NFR-PLAT-01): the third-party
// notices first, then `tauri build` with app/tauri.release.conf.json merged
// in, which puts them and the app's licences in the bundles. With the
// updater's signing key in the environment (`TAURI_SIGNING_PRIVATE_KEY`, the
// release workflow's secret), app/tauri.updater.conf.json too: each bundle's
// update and its signature (NFR-DIST-02). On macOS the app is signed with the
// self-signed identity when there is one, and checked against install.sh's
// pin (ui/scripts/macos-signing.mjs, NFR-DIST-01). Arguments go to `tauri
// build`, e.g. `--target universal-apple-darwin` or `--bundles deb`.
//   npm run app:build [-- <tauri build options>]
import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import cli from '@tauri-apps/cli';
import { checkSigned, signingIdentity, withIdentity } from './macos-signing.mjs';

const root = (p) => fileURLToPath(new URL(`../../${p}`, import.meta.url));
const args = process.argv.slice(2);
// First, so a release with no identity stops before it builds.
const identity = process.platform === 'darwin' ? signingIdentity() : null;
execFileSync(process.execPath, [fileURLToPath(new URL('notices.mjs', import.meta.url))], { stdio: 'inherit' });
process.env.TAURI_APP_PATH = root('app');
const updates = process.env.TAURI_SIGNING_PRIVATE_KEY ? ['--config', root('app/tauri.updater.conf.json')] : [];
const build = () =>
  cli.run(['build', '--config', root('app/tauri.release.conf.json'), ...updates, ...args], 'npm run app:build');

if (identity) {
  await withIdentity(identity, build);
  const target = args[args.indexOf('--target') + 1];
  const app = root(`target/${args.includes('--target') ? `${target}/` : ''}release/bundle/macos/Halid.app`);
  if (existsSync(app)) checkSigned(app, identity);
} else {
  await build();
}
