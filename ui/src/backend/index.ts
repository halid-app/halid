// The engine in the desktop app; everywhere else the mock: the real core as WebAssembly, on sample data.
import type { Backend } from './client';

let current: Backend | null = null;

export function backend(): Backend {
  if (!current) throw new Error('the backend has not started');
  return current;
}

const inTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

// The modes are constants in the app's builds, so the mock and its WebAssembly are dropped from them.
const forHere = async (): Promise<Backend> => {
  if (import.meta.env.MODE === 'app' || import.meta.env.MODE === 'e2e' || inTauri())
    return (await import('./tauri')).createTauriBackend();
  return (await import('./mock')).createMockBackend();
};

export async function startBackend(make: () => Promise<Backend> = forHere): Promise<Backend> {
  current = await make();
  return current;
}

export { CommandFailure, EngineNotStarted, EngineStopped, type Backend } from './client';
export type { FrameRef, Picture, PreviewView } from './previews';
