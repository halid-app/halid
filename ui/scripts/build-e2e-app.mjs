// Builds the desktop app for the real-app tests (e2e-app/): the release
// profile with the `e2e` feature (an embedded WebDriver server) and
// app/tauri.e2e.conf.json merged in, into its own target folder so a
// release build next to it is never the test build.
//   npm run app:build:e2e   ->  ../target/e2e/release/halid-app
import { fileURLToPath } from 'node:url';
import cli from '@tauri-apps/cli';

const root = (p) => fileURLToPath(new URL(`../../${p}`, import.meta.url));
process.env.TAURI_APP_PATH = root('app');
process.env.CARGO_TARGET_DIR = root('target/e2e');
await cli.run(
  ['build', '--no-bundle', '--features', 'e2e', '--config', root('app/tauri.e2e.conf.json')],
  'npm run app:build:e2e',
);
