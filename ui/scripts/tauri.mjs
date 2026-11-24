// Runs the Tauri CLI on the desktop app in ../app (SPEC §9.2):
// `npm run app:dev`, `npm run app:build`, or `npm run tauri -- <command>`.
// The CLI looks for the app below the current folder, so it is pointed at
// ../app explicitly. Setting the variable here, rather than in the npm
// script, works the same in every shell, Windows included.
import { fileURLToPath } from 'node:url';
import cli from '@tauri-apps/cli';

process.env.TAURI_APP_PATH = fileURLToPath(new URL('../../app', import.meta.url));
const args = process.argv.slice(2);
// The window follows the dev server to HALID_UI_PORT (vite.config.ts). Before
// any `--`, which starts the app's own arguments.
const port = process.env.HALID_UI_PORT;
if (args[0] === 'dev' && port) {
  args.splice(1, 0, '--config', JSON.stringify({ build: { devUrl: `http://127.0.0.1:${port}` } }));
}
await cli.run(args, 'npm run tauri --');
