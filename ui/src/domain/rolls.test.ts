import { describe, expect, it } from 'vitest';
import { seedRolls } from '../mock/seed';
import { shotText } from './dates';
import { fmt } from './formats';
import { libraryList } from './library';
import { acceptedCount, libraryRowInfo, pickFrames, variantAt } from './rolls';

const rolls = seedRolls();
const base = { search: '', filters: {}, sort: 'shot' as const };

describe('libraryRowInfo', () => {
  const list = libraryList(rolls, base);
  const info = (id: string) => {
    const i = list.findIndex((r) => r.id === id);
    return libraryRowInfo(list, list[i], i, 'shot', fmt(list[i]).label, shotText(list[i]));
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
  const pt = rolls.find((r) => r.id === 'pt')!;
  it('the pick is what the library shows', () => {
    expect(pickFrames(pt)).toBe(pt.scans[0].variants[0].frames);
    expect(acceptedCount(pt)).toBe(36);
  });
  it('each variant keeps its own frames (FR-VER-02)', () => {
    const warm = variantAt(pt, { s: 0, v: 1 }).variant;
    expect(warm.frames.filter((f) => f.state === 'ACCEPTED')).toHaveLength(12);
  });
});
