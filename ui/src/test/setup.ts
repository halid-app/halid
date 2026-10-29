import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { cleanup } from '@testing-library/react';
import { afterEach, beforeEach } from 'vitest';
import { setWasmSource } from '../backend/mock/wasm';
import { startSession } from '../store/session';

// Outside a browser the mock's core is read from disk (`npm run wasm` builds it).
// (Under jsdom, import.meta.url isn't a file URL: the tests run from ui/.)
setWasmSource(() => readFile(resolve('src/backend/mock/halid_wasm.wasm')));

// Every test starts on a fresh mock backend, at the library.
beforeEach(() => startSession());
afterEach(() => cleanup());
