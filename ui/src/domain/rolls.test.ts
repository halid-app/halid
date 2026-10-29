import { describe, expect, it } from 'vitest';
import { libraryRolls, useData } from '../store/data';
import { shotText } from './dates';
import { fmt } from './formats';
import { driveOf, findScan, isOffline, libraryRowInfo, scansOf, summaryFrames, variantOf } from './rolls';

const d = () => useData.getState();

describe('libraryRowInfo', () => {
  const info = (id: string) => {
    const list = libraryRolls();
    const i = list.findIndex((r) => r.id === id);
    return libraryRowInfo(list, list[i], i, 'shot', fmt(list[i].format).label, shotText(list[i].shot));
  };

  it('groups rolls shot on the same day under one heading', () => {
    expect(info('hp2').dayHeading).toBe('3 JUL 2026 · 2 ROLLS');
    expect(info('hp').dayHeading).toBeNull();
    expect(info('hp2').seqText).toBe('2/2');
  });

  it('names the camera only when same-day cameras differ, and drops the date when grouped', () => {
    expect(info('hp').meta).toBe('Ilford HP5 Plus · 120 · 6×6 · Hasselblad 500C/M · 1 scan');
    expect(info('pt').meta).toBe('Kodak Portra 400 · 35mm · 12–19 Aug 2026 · 2 scans');
  });
});

describe('scans and variants', () => {
  const scans = () => scansOf(d().rolls.pt, d().setups, d().flats);

  it('lists scans newest first, numbered from the oldest, with their setups', () => {
    // Each with its own copy of its setup; Scan 1's flat-field has since moved.
    expect(scans().map((s) => [s.name, s.date, s.setup?.name, s.flat])).toEqual([
      ['Scan 2', '2 Sep 2026', 'Copy stand · LED panel · 60mm macro 1:1', 'flat'],
      ['Scan 1', '21 Aug 2026', 'Old light box', 'missing'],
    ]);
  });

  it('the pick is what the library shows, from the scan summary', () => {
    const { scan, variant } = variantOf(scans(), d().rolls.pt.pick);
    expect([scan?.name, variant?.name]).toEqual(['Scan 2', 'neutral']);
    expect(summaryFrames(scan, variant).every((f) => f.state === 'accepted')).toBe(true);
  });

  it('each variant keeps its own frames (FR-VER-02)', () => {
    const warm = variantOf(scans(), { scan: 'pt-2', variant: 'v-warm' });
    expect(summaryFrames(warm.scan, warm.variant).filter((f) => f.state === 'accepted')).toHaveLength(12);
  });

  it('finds the roll that holds a scan, in the library as a map or a list', () => {
    const found = findScan(d().rolls, 'pt-1');
    expect([found?.roll.id, found?.entry.id]).toEqual(['pt', 'pt-1']);
    expect(findScan(Object.values(d().rolls), 'pt-2')?.roll.id).toBe('pt');
    expect(findScan(d().rolls, 'no-such-scan')).toBeUndefined();
    expect(findScan(d().rolls, null)).toBeUndefined();
  });
});

describe('offline', () => {
  it('a roll is offline when one of its scans is, and the drive is named', () => {
    expect(isOffline(d().rolls.tx, d().offline)).toBe(true);
    expect(isOffline(d().rolls.cs, d().offline)).toBe(false);
    expect(driveOf('/Volumes/ARCHIVE-02/2026/trix-june')).toBe('ARCHIVE-02');
  });
});
