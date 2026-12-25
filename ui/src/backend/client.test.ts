import { describe, expect, it } from 'vitest';
import { CommandFailure, createBackend, type Platform, type Transport } from './client';
import type { Batch, Command, Response } from './contract.gen';
import type { Previews } from './previews';

const previews = {} as Previews;
const platform: Platform = {
  chooseFolder: async () => null,
  chooseRaw: async () => null,
  onDropFolder: () => () => {},
  onFocus: () => () => {},
  chooseExportFolder: async () => null,
  chooseKeyMapToSave: async () => null,
  chooseKeyMap: async () => null,
  setScale: async () => {},
  openUrl: async () => {},
  thirdPartyNotices: async () => null,
  changelog: async () => null,
  onMenu: () => () => {},
  reveal: async () => {},
  quit: async () => {},
  onQuitRequested: () => () => {},
  log: () => {},
  appInfo: async () => ({ version: 'test', os: 'test', logPath: null, updates: false }),
  checkUpdate: async () => ({ type: 'notSetUp' }),
  downloadUpdate: async () => {},
  installUpdate: async () => {},
};

/** A transport whose responses and batches the test releases by hand. */
function fakeTransport() {
  const sent: Command[] = [];
  const pending: ((r: Response) => void)[] = [];
  let listener: ((b: Batch) => void) | null = null;
  const transport: Transport = {
    send(command) {
      sent.push(command);
      return new Promise((resolve) => pending.push(resolve));
    },
    onBatch(l) {
      listener = l;
      return () => (listener = null);
    },
  };
  return {
    transport,
    sent,
    respond: (r: Response) => pending.shift()!(r),
    batch: (seq: number) => listener!({ seq, events: [] }),
  };
}

const flush = () => new Promise((r) => setTimeout(r, 0));
const done = (seq: number): Response => ({ seq, outcome: { status: 'ok', value: { type: 'done' } } });

describe('the backend client', () => {
  it('sends one command at a time, in order', async () => {
    const t = fakeTransport();
    const b = createBackend(t.transport, previews, platform);
    void b.call({ type: 'snapshot' });
    void b.call({ type: 'getCatalog' });
    await flush();
    expect(t.sent.map((c) => c.type)).toEqual(['snapshot']);
    t.batch(1);
    t.respond(done(1));
    await flush();
    expect(t.sent.map((c) => c.type)).toEqual(['snapshot', 'getCatalog']);
  });

  it('resolves a call only once its batch has been applied', async () => {
    const t = fakeTransport();
    const b = createBackend(t.transport, previews, platform);
    const seen: number[] = [];
    b.subscribe((batch) => seen.push(batch.seq));
    let resolved = false;
    void b.call({ type: 'snapshot' }).then(() => (resolved = true));
    await flush();
    t.respond(done(1));
    await flush();
    expect(resolved).toBe(false);
    t.batch(1);
    await flush();
    expect([resolved, seen]).toEqual([true, [1]]);
  });

  it('rejects with the reason the core gave, and carries on', async () => {
    const t = fakeTransport();
    const b = createBackend(t.transport, previews, platform);
    const refused = b.call({ type: 'closeScan' });
    const next = b.call({ type: 'snapshot' });
    await flush();
    t.batch(1);
    t.respond({ seq: 1, outcome: { status: 'error', value: { type: 'noOpenScan' } } });
    await expect(refused).rejects.toEqual(new CommandFailure({ type: 'noOpenScan' }));
    await flush();
    t.batch(2);
    t.respond(done(2));
    await expect(next).resolves.toEqual({ type: 'done' });
    await expect(b.idle()).resolves.toBeUndefined();
  });
});
