// The real-app tests' build, in its own target folder so a release build is never the test build.
import { fileURLToPath } from 'node:url';
import cli from '@tauri-apps/cli';

const root = (p) => fileURLToPath(new URL(`../../${p}`, import.meta.url));
process.env.TAURI_APP_PATH = root('app');
process.env.CARGO_TARGET_DIR = root('target/e2e');
await cli.run(
  ['build', '--no-bundle', '--features', 'e2e', '--config', root('app/tauri.e2e.conf.json')],
  'pnpm run app:build:e2e',
);
