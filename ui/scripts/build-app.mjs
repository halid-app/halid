// The app's bundles (NFR-PLAT-01): `npm run app:build [-- <tauri build options>]`.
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
