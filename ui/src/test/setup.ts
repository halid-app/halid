import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { cleanup } from '@testing-library/react';
import { afterEach, aroundEach, beforeEach } from 'vitest';
import { setWasmSource } from '../backend/mock/wasm';
import { startSession } from '../store/session';
import { runBound } from './late';

// Read from ui/ (the tests' directory): under jsdom, import.meta.url isn't a file URL.
setWasmSource(() => readFile(resolve('src/backend/mock/halid_wasm.wasm')));

// jsdom lays nothing out, so it has no scrollIntoView: the e2e tests check what it shows. Node-only files have no Element.
if (typeof Element !== 'undefined') Element.prototype.scrollIntoView = () => {};

aroundEach((runTest, { signal }) => runBound(runTest, signal));
// Every test starts on a fresh mock backend, at the library.
beforeEach(() => startSession());
afterEach(() => cleanup());
