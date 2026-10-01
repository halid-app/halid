// The desktop app's backend: the engine (crates/fc-engine) behind two Tauri
// commands. `dispatch` sends one command; `subscribe` hands the engine a
// channel that carries every batch of events, in order (SPEC §9.3).
import { Channel, invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { createBackend, type Backend } from './client';
import type { Batch, Command, Response } from './contract.gen';
import type { FrameRef, Previews } from './previews';

/** The engine's previews protocol (SPEC §9.4); Windows serves it as http://fc.localhost. */
const BASE =
  typeof navigator !== 'undefined' && navigator.userAgent.includes('Windows')
    ? 'http://fc.localhost/'
    : 'fc://localhost/';

const embedded = (ref: FrameRef) => `${BASE}embedded/${ref.scan}/${ref.frame}`;

const previews: Previews = {
  frame: (ref, rev, size, before) => ({
    src: `${BASE}preview/${ref.scan}/${ref.variant}/${ref.frame}?size=${size}&rev=${rev}${before ? '&before=1' : ''}`,
  }),
  thumb: (ref, look) => ({ src: `${BASE}thumb/${ref.scan}/${ref.frame}/${look}`, placeholder: embedded(ref) }),
  embedded: (ref) => ({ src: embedded(ref) }),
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
