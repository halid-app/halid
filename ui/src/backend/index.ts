// The backend the app runs on: the engine in the desktop app, and everywhere
// else (the browser build, the tests) the mock: the real core as
// WebAssembly, on sample data.
import type { Backend } from './client';

let current: Backend | null = null;

/** The running backend. */
export function backend(): Backend {
  if (!current) throw new Error('the backend has not started');
  return current;
}

/** Running inside the Tauri window. */
const inTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

/** The backend for where the app runs. Each is loaded only where it's used. */
const forHere = async (): Promise<Backend> =>
  inTauri() ? (await import('./tauri')).createTauriBackend() : (await import('./mock')).createMockBackend();

/** Start a backend: the one for where the app runs, unless one is given. */
export async function startBackend(make: () => Promise<Backend> = forHere): Promise<Backend> {
  current = await make();
  return current;
}

export { CommandFailure, type Backend } from './client';
export type { ClipEnd, FrameRef, GpuSource, Picture, PreviewView, Previews } from './previews';
