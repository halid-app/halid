// Builds fc-state for WebAssembly (crates/fc-wasm) into
// src/backend/mock/fc_wasm.wasm, where the mock backend loads it (#12).
// `npm run wasm`; dev, test, build and e2e run it first. Needs the Rust
// toolchain with the wasm32-unknown-unknown target.
import { execFileSync } from 'node:child_process';
import { copyFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));
// Where cargo puts it: CARGO_TARGET_DIR when set (the e2e app's build sets it).
const target = path.resolve(root, process.env.CARGO_TARGET_DIR ?? 'target');
execFileSync(
  'cargo',
  ['build', '-p', 'fc-wasm', '--target', 'wasm32-unknown-unknown', '--profile', 'wasm', '--locked', '--quiet'],
  {
    cwd: root,
    stdio: 'inherit',
  },
);
copyFileSync(
  path.join(target, 'wasm32-unknown-unknown', 'wasm', 'fc_wasm.wasm'),
  new URL('../src/backend/mock/fc_wasm.wasm', import.meta.url),
);
