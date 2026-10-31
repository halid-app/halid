import { describe, expect, it } from 'vitest';
import { libraryRolls } from '../store/data';
import { libraryMonths, monthOf, wantsRail } from './months';

describe('the library’s months', () => {
  it('groups the rolls by the month they were shot in, as the library lists them', () => {
    const months = libraryMonths(libraryRolls(), 'shot')!;
    expect(months.map((m) => [m.key, m.label, m.first, m.count])).toEqual([
      ['2026-09', 'Sep 2026', 0, 1],
      ['2026-08', 'Aug 2026', 1, 1],
      ['2026-07', 'Jul 2026', 2, 2],
      ['2026-06', 'Jun 2026', 4, 1],
      ['2026-05', 'May 2026', 5, 1],
    ]);
  });

  it('puts the rolls without the date last, and has none for the sorts that aren’t by a date', () => {
    const [a, b] = libraryRolls();
    const undated = { ...b, shot: {}, scans: [] };
    expect(libraryMonths([a, undated], 'shot')!.map((m) => m.label)).toEqual(['Sep 2026', 'No shot date']);
    expect(libraryMonths([undated], 'scan')!.map((m) => m.label)).toEqual(['No scan date']);
    expect(libraryMonths(libraryRolls(), 'name')).toBeNull();
    expect(libraryMonths(libraryRolls(), 'stock')).toBeNull();
  });

  it('sorted by scan date, goes by each roll’s latest scan', () => {
    const [a] = libraryRolls();
    const scan = (scanDate: string) => ({ ...a.scans[0], summary: { ...a.scans[0].summary!, scanDate } });
    const roll = { ...a, scans: [scan('2026-08-30'), scan('2026-10-02')] };
    expect(libraryMonths([roll], 'scan')!.map((m) => m.key)).toEqual(['2026-10']);
  });

  it('finds a roll’s month, and wants the rail only for a long library over several months', () => {
    const months = libraryMonths(libraryRolls(), 'shot')!;
    expect([0, 1, 2, 3, 4, 5].map((i) => monthOf(months, i))).toEqual([0, 1, 2, 2, 3, 4]);
    expect(wantsRail(months, 6)).toBe(false);
    expect(wantsRail(months, 11)).toBe(true);
    expect(wantsRail(months.slice(0, 1), 50)).toBe(false);
    expect(wantsRail(null, 50)).toBe(false);
  });
});
