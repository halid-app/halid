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

/**
 * The backend for where the app runs. Each is loaded only where it's used,
 * and the desktop app's builds (`--mode app`, `--mode e2e`) leave the mock
 * and its WebAssembly core out altogether (#167): the modes are constants
 * there, so what follows their return is dropped.
 */
const forHere = async (): Promise<Backend> => {
  if (import.meta.env.MODE === 'app' || import.meta.env.MODE === 'e2e' || inTauri())
    return (await import('./tauri')).createTauriBackend();
  return (await import('./mock')).createMockBackend();
};

/** Start a backend: the one for where the app runs, unless one is given. */
export async function startBackend(make: () => Promise<Backend> = forHere): Promise<Backend> {
  current = await make();
  return current;
}

export { CommandFailure, EngineStopped, type AppInfo, type Backend } from './client';
export type { ClipEnd, FrameRef, GpuSource, Picture, PreviewView, Previews } from './previews';
