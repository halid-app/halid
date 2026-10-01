import { describe, expect, it, vi } from 'vitest';
import type { Batch } from './contract.gen';

const invoked: [string, unknown][] = [];
const channels: { onmessage: (b: Batch) => void }[] = [];

vi.mock('@tauri-apps/api/core', () => ({
  Channel: class {
    onmessage: (b: Batch) => void = () => {};
    constructor() {
      channels.push(this);
    }
  },
  invoke: async (cmd: string, args: unknown) => {
    invoked.push([cmd, args]);
    if (cmd === 'dispatch') {
      channels[0]?.onmessage({ seq: 1, events: [] });
      return { seq: 1, outcome: { status: 'ok', value: { type: 'done' } } };
    }
    return null;
  },
}));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: async () => '/Volumes/SCANS/roll 12' }));

describe('the desktop app backend', () => {
  it('subscribes once, then sends every command through dispatch', async () => {
    const { createTauriBackend } = await import('./tauri');
    const b = await createTauriBackend();
    expect(invoked.map(([cmd]) => cmd)).toEqual(['subscribe']);
    const seen: number[] = [];
    b.subscribe((batch) => seen.push(batch.seq));
    await expect(b.call({ type: 'snapshot' })).resolves.toEqual({ type: 'done' });
    expect(invoked[1]).toEqual(['dispatch', { command: { type: 'snapshot' } }]);
    expect(seen).toEqual([1]);
    await expect(b.platform.chooseFolder()).resolves.toBe('/Volumes/SCANS/roll 12');
  });
});
