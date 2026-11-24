import { describe, expect, it } from 'vitest';
import { libraryRolls, useData } from '../store/data';
import { shotText } from './dates';
import { fmt } from './formats';
import {
  driveOf,
  findScan,
  isOffline,
  libraryRowInfo,
  pickAfterDelete,
  pickAfterRemoveScan,
  scansOf,
  summaryFrames,
  variantOf,
} from './rolls';

const d = () => useData.getState();

describe('libraryRowInfo', () => {
  const info = (id: string) => {
    const list = libraryRolls();
    const i = list.findIndex((r) => r.id === id);
    return libraryRowInfo(list, list[i], i, {
      sort: 'shot',
      formatLabel: fmt(list[i].format).label,
      shot: shotText(list[i].shot),
      stockNamed: !!d().view?.stockNamed.includes(id),
    });
  };

  it('keeps rolls shot on the same day close', () => {
    const list = libraryRolls();
    const [first, second] = ['hp2', 'hp'].sort(
      (a, b) => list.findIndex((r) => r.id === a) - list.findIndex((r) => r.id === b),
    );
    expect([info(first).tight, info(second).tight]).toEqual([false, true]);
    expect(info('pt').tight).toBe(false);
    expect(info('hp2').seqText).toBe('2 of 2');
  });

  it('names the camera only when same-day cameras differ, and the stock unless the name says it', () => {
    expect(info('hp').meta).toBe('Ilford HP5 Plus · 120 · 6×6 · 3 Jul 2026 · Hasselblad 500C/M · 1 scan');
    // "Portra 400 · Aug 2026": the stock is in the name already.
    expect(info('pt').meta).toBe('35mm · 12–19 Aug 2026 · 2 scans');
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

  it('deleting the pick moves it to the variant before, or the second (FR-VER-03)', () => {
    const { scan, variant } = variantOf(scans(), d().rolls.pt.pick);
    const [neutral, warm] = scan!.variants;
    expect([variant, neutral.name, warm.name]).toEqual([neutral, 'neutral', 'warm']);
    expect(pickAfterDelete(d().rolls.pt, scan, neutral)).toBe(warm);
    expect(pickAfterDelete(d().rolls.pt, scan, warm)).toBeUndefined();
    const second = { ...d().rolls.pt, pick: { scan: 'pt-2', variant: warm.id } };
    expect(pickAfterDelete(second, scan, warm)).toBe(neutral);
  });

  it('removing the scan that holds the pick moves it to another scan’s first variant', () => {
    const [two, one] = scans();
    const next = pickAfterRemoveScan(d().rolls.pt, scans(), two);
    expect([next?.scan.name, next?.variant.name]).toEqual(['Scan 1', 'default']);
    expect(pickAfterRemoveScan(d().rolls.pt, scans(), one)).toBeUndefined();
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
