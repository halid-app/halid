// vitest starts the next test when one times out, but lets the late one run on (#696).
import { AsyncLocalStorage } from 'node:async_hooks';
import { act } from '@testing-library/react';

// A test's own signal, which vitest aborts on its timeout: a module-level one would be the next test's by then.
const testSignal = new AsyncLocalStorage<AbortSignal>();
let acting: Promise<unknown> = Promise.resolve();

/** Runs a test with its signal, then waits for an act() it left in flight: act()s that overlap leave React's scope broken. */
export async function runBound(runTest: () => Promise<void>, signal: AbortSignal) {
  await testSignal.run(signal, runTest);
  await acting;
}

/** Stops a test past its timeout before it acts in the next test's app. */
export const stopIfLate = () => testSignal.getStore()?.throwIfAborted();

/** An async act(), stopping a test past its timeout before and after it. */
export async function step(run: () => Promise<void>) {
  stopIfLate();
  const done = Promise.resolve(act(run));
  acting = done.catch(() => {});
  await done;
  stopIfLate();
}
