// Builds the desktop app's bundles (#117, NFR-PLAT-01): the third-party
// notices first, then `tauri build` with app/tauri.release.conf.json merged
// in, which puts them and the app's licences in the bundles. With the
// updater's signing key in the environment (`TAURI_SIGNING_PRIVATE_KEY`, the
// release workflow's secret), app/tauri.updater.conf.json too: each bundle's
// update and its signature (NFR-DIST-02). Arguments go to `tauri build`,
// e.g. `--target universal-apple-darwin` or `--bundles deb`.
//   npm run app:build [-- <tauri build options>]
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import cli from '@tauri-apps/cli';

const root = (p) => fileURLToPath(new URL(`../../${p}`, import.meta.url));
execFileSync(process.execPath, [fileURLToPath(new URL('notices.mjs', import.meta.url))], { stdio: 'inherit' });
process.env.TAURI_APP_PATH = root('app');
const updates = process.env.TAURI_SIGNING_PRIVATE_KEY ? ['--config', root('app/tauri.updater.conf.json')] : [];
await cli.run(
  ['build', '--config', root('app/tauri.release.conf.json'), ...updates, ...process.argv.slice(2)],
  'npm run app:build',
);
