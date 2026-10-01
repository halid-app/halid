// Builds fc-state for WebAssembly (crates/fc-wasm) into
// src/backend/mock/fc_wasm.wasm, where the mock backend loads it (#12).
// `npm run wasm`; dev, test, build and e2e run it first. Needs the Rust
// toolchain with the wasm32-unknown-unknown target.
import { execFileSync } from 'node:child_process';
import { copyFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));
execFileSync(
  'cargo',
  ['build', '-p', 'fc-wasm', '--target', 'wasm32-unknown-unknown', '--profile', 'wasm', '--locked', '--quiet'],
  {
    cwd: root,
    stdio: 'inherit',
  },
);
copyFileSync(
  new URL('../../target/wasm32-unknown-unknown/wasm/fc_wasm.wasm', import.meta.url),
  new URL('../src/backend/mock/fc_wasm.wasm', import.meta.url),
);
