import { describe, expect, it } from 'vitest';
import { backend } from '../backend';
import { applyBatch, useData } from './data';

const d = () => useData.getState();

describe('the data store', () => {
  it('holds what the snapshot sent: every roll, the offline scans and the query result', () => {
    expect(d().order).toEqual(['cs', 'pt', 'hp', 'hp2', 'tx', 'gd']);
    expect(Object.keys(d().offline).sort()).toEqual(['gd-1', 'tx-1']);
    expect(d().view?.rolls).toEqual(['cs', 'pt', 'hp2', 'hp', 'tx', 'gd']);
    expect(d().catalog.stocks.length).toBeGreaterThanOrEqual(30);
  });

  it('replaces only the frames an event names, so other tiles keep their props', async () => {
    await backend().call({ type: 'openScan', scan: 'cs-1', variant: 'default' });
    const before = d().frames;
    await backend().call({ type: 'applyAction', frame: 'f016', action: { type: 'accept' } });
    const after = d().frames;
    expect(after.f016).not.toBe(before.f016);
    expect(after.f016.edit.state).toBe('accepted');
    expect(after.f015).toBe(before.f015);
    expect(after.f017).toBe(before.f017);
  });

  it('applies a batch as one change', () => {
    let changes = 0;
    const stop = useData.subscribe(() => changes++);
    applyBatch({
      seq: 99,
      events: [
        { type: 'scanStatus', scan: 'tx-1', offline: false },
        { type: 'rollsRemoved', rolls: ['hp'] },
      ],
    });
    stop();
    expect(changes).toBe(1);
    expect(d().offline).toEqual({ 'gd-1': true });
    expect(d().order).not.toContain('hp');
  });

  it('drops a render of an older revision', async () => {
    await backend().call({ type: 'openScan', scan: 'cs-1', variant: 'default' });
    const f = d().frames.f016;
    applyBatch({
      seq: 99,
      events: [
        {
          type: 'frameRendered',
          frame: 'f016',
          rev: f.rev - 1,
          stats: { histogram: [], clipLow: 1, clipHigh: 1, ev: 9, levels: null, points: null, density: [] },
          verdict: { tone: 'shadowsClipping', clipsLow: true, clipsHigh: true, remedies: [] },
        },
      ],
    });
    expect(d().frames.f016).toBe(f);
  });

  it('knows where the open scan’s settings are kept when its folder can’t take them (FR-DATA-02)', async () => {
    await backend().call({ type: 'openScan', scan: 'cs-1', variant: 'default' });
    expect(d().open?.keptAt).toBeNull();
    applyBatch({ seq: 1000, events: [{ type: 'scanKeptAt', scan: 'cs-1', at: '/data/scans/0123456789abcdef' }] });
    expect(d().open?.keptAt).toBe('/data/scans/0123456789abcdef');
    applyBatch({ seq: 1001, events: [{ type: 'scanKeptAt', scan: 'pt-1', at: '/elsewhere' }] });
    expect(d().open?.keptAt).toBe('/data/scans/0123456789abcdef');
  });
});
