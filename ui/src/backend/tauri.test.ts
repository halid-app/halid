import { describe, expect, it, vi } from 'vitest';
import type { Batch } from './contract.gen';

const invoked: [string, unknown][] = [];
const channels: { onmessage: (b: Batch) => void }[] = [];
/** What the app's `dispatch` refuses with, when it does. */
let refusal: unknown = null;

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
      if (refusal) throw refusal;
      channels[0]?.onmessage({ seq: 1, events: [] });
      return { seq: 1, outcome: { status: 'ok', value: { type: 'done' } } };
    }
    return null;
  },
}));
const opened: unknown[] = [];
vi.mock('@tauri-apps/plugin-dialog', () => ({
  open: async (options: unknown) => {
    opened.push(options);
    return '/Volumes/SCANS/roll 12';
  },
}));
type DragDrop = { payload: { type: 'enter' | 'over' | 'drop' | 'leave'; paths?: string[] } };
const drops: ((e: DragDrop) => void)[] = [];
let unlistened = 0;
vi.mock('@tauri-apps/api/webview', () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: async (handler: (e: DragDrop) => void) => {
      drops.push(handler);
      return () => unlistened++;
    },
  }),
}));

describe('the desktop app backend', () => {
  it('says why the engine refused a command: it stopped, or never started and why (NFR-REL-03)', async () => {
    const { createTauriBackend } = await import('./tauri');
    const { EngineNotStarted, EngineStopped } = await import('./client');
    const b = await createTauriBackend();
    refusal = { type: 'stopped' };
    await expect(b.call({ type: 'snapshot' })).rejects.toBeInstanceOf(EngineStopped);
    const why = {
      type: 'notStarted',
      problem: { type: 'newer', file: '/lib/config/preferences.json', found: 99, supported: 2 },
    };
    refusal = why;
    await expect(b.call({ type: 'snapshot' })).rejects.toEqual(new EngineNotStarted(why as never));
    await expect(b.call({ type: 'snapshot' })).rejects.toHaveProperty('why', why);
    refusal = { type: 'alreadyOpen' };
    await expect(b.call({ type: 'snapshot' })).rejects.toHaveProperty('why', { type: 'alreadyOpen' });
    refusal = 'command dispatch not found';
    await expect(b.call({ type: 'snapshot' })).rejects.toBe('command dispatch not found');
    refusal = null;
    invoked.length = 0;
    channels.length = 0;
  });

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

  it('opens the folder picker beside a folder, and serves a listed folder’s thumbnails and a flat’s picture', async () => {
    const { createTauriBackend } = await import('./tauri');
    const b = await createTauriBackend();
    await b.platform.chooseFolder({ near: '/Volumes/SCANS/roll 12' });
    expect(opened.at(-1)).toEqual({
      directory: true,
      title: 'Choose a folder of RAW files',
      defaultPath: '/Volumes/SCANS',
    });
    await b.platform.chooseFolder({ near: 'D:\\Scans\\roll 12', locate: 'Portra 400 · Aug 2026' });
    expect(opened.at(-1)).toEqual({ directory: true, title: 'Locate Portra 400 · Aug 2026', defaultPath: 'D:\\Scans' });
    // The folder is one part of the path, encoded: the engine serves only the folder it listed.
    expect(b.previews.listed('D:\\Scans\\roll 12', 'DSC_0001.NEF').src).toBe(
      'fc://localhost/listed/D%3A%5CScans%5Croll%2012/DSC_0001.NEF',
    );
    // A flat-field's picture by its path, as one part.
    expect(b.previews.flat('D:\\Scans\\roll 12\\_1122241.RW2').src).toBe(
      'fc://localhost/flat/D%3A%5CScans%5Croll%2012%5C_1122241.RW2',
    );
  });

  it('picks RAW files of either case, and passes on dropped folders', async () => {
    const { createTauriBackend } = await import('./tauri');
    const b = await createTauriBackend();
    await b.platform.chooseRaw(['nef', 'dng']);
    expect(opened.at(-1)).toMatchObject({ filters: [{ extensions: ['nef', 'dng', 'NEF', 'DNG'] }] });
    const got: string[] = [];
    const stop = b.platform.onDropFolder((path) => got.push(path));
    await Promise.resolve();
    drops[0]({ payload: { type: 'over' } });
    drops[0]({ payload: { type: 'drop', paths: ['/Volumes/SCANS/roll 13'] } });
    expect(got).toEqual(['/Volumes/SCANS/roll 13']);
    stop();
    expect(unlistened).toBe(1);
  });
});
