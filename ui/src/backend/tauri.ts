// The desktop app's backend: the engine (crates/fc-engine) behind two Tauri
// commands. `dispatch` sends one command; `subscribe` hands the engine a
// channel that carries every batch of events, in order (SPEC §9.3).
import { Channel, invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { createBackend, type Backend } from './client';
import type { Batch, Command, Response } from './contract.gen';
import type { Previews } from './previews';

/** Frames are placeholders until the preview protocol (fc://preview, #13). */
const previews: Previews = {
  frame: () => ({ src: '' }),
  thumb: () => ({ src: '' }),
  incoming: () => ({ src: '' }),
};

export async function createTauriBackend(): Promise<Backend> {
  const listeners = new Set<(batch: Batch) => void>();
  const channel = new Channel<Batch>();
  channel.onmessage = (batch) => {
    for (const listener of listeners) listener(batch);
  };
  await invoke('subscribe', { onBatch: channel });
  return createBackend(
    {
      send: (command: Command) => invoke<Response>('dispatch', { command }),
      onBatch(listener) {
        listeners.add(listener);
        return () => listeners.delete(listener);
      },
    },
    previews,
    {
      async chooseFolder() {
        const path = await open({ directory: true, title: 'Choose a folder of RAW files' });
        return typeof path === 'string' ? path : null;
      },
    },
  );
}
