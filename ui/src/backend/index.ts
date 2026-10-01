// The backend the app runs on. The browser build, the tests and (until the
// Tauri backend lands, #7) the desktop window run on the mock: the real core
// as WebAssembly, on sample data.
import type { Backend } from './client';

let current: Backend | null = null;

/** The running backend. */
export function backend(): Backend {
  if (!current) throw new Error('the backend has not started');
  return current;
}

/** Start a backend: the mock unless one is given. */
export async function startBackend(make?: () => Promise<Backend>): Promise<Backend> {
  current = await (make ?? (async () => (await import('./mock')).createMockBackend()))();
  return current;
}

export { CommandFailure, type Backend } from './client';
export type { FrameRef, Picture, Previews } from './previews';
