import { describe, expect, it, vi } from 'vitest';
import type { Batch } from './contract.gen';

const invoked: [string, unknown][] = [];
const channels: { onmessage: (b: Batch) => void }[] = [];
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
    setZoom: async () => {},
  }),
}));
// In device pixels, on a MacBook's screen: its work area starts below the menu bar.
const frame = { x: 0, y: 0, width: 0, height: 0 };
let titleBar = 0;
const moves: [number, number][] = [];
vi.mock('@tauri-apps/api/window', async () => {
  const { PhysicalPosition, PhysicalSize } = await import('@tauri-apps/api/dpi');
  return {
    currentMonitor: async () => ({
      scaleFactor: 2,
      workArea: { position: new PhysicalPosition(0, 64), size: new PhysicalSize(3024, 1900) },
    }),
    getCurrentWindow: () => ({
      outerSize: async () => new PhysicalSize(frame.width, frame.height),
      innerSize: async () => new PhysicalSize(frame.width, frame.height - titleBar),
      outerPosition: async () => new PhysicalPosition(frame.x, frame.y),
      // As tao meets a minimum for the inside: the window grows, its top-left corner kept.
      setMinSize: async (min: { width: number; height: number }) => {
        frame.width = Math.max(frame.width, min.width * 2);
        frame.height = Math.max(frame.height, min.height * 2 + titleBar);
      },
      setPosition: async (to: { x: number; y: number }) => {
        moves.push([to.x, to.y]);
        Object.assign(frame, { x: to.x, y: to.y });
      },
    }),
  };
});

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

  it('keeps a window the scale grows on the screen, and leaves one it doesn’t grow where it is (#748)', async () => {
    const { createTauriBackend } = await import('./tauri');
    const b = await createTauriBackend();
    // Low on the screen, its title bar outside the page as on Windows: 200%'s minimum is the work area less the bar.
    titleBar = 64;
    Object.assign(frame, { x: 200, y: 600, width: 2880, height: 1800 });
    await b.platform.setScale(2);
    expect(frame).toEqual({ x: 0, y: 64, width: 3024, height: 1900 });
    // Partly off the screen by hand, and already bigger than 100%'s minimum.
    titleBar = 0;
    Object.assign(frame, { x: 2000, y: 1500, width: 2000, height: 1200 });
    moves.length = 0;
    await b.platform.setScale(1);
    expect(moves).toEqual([]);
  });
});
