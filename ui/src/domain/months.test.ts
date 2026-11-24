import { describe, expect, it } from 'vitest';
import type { LibraryView } from '../backend/contract.gen';
import { useData } from '../store/data';
import { libraryMonths, monthOf, wantsRail } from './months';

const view = () => useData.getState().view;

describe('the library’s months', () => {
  it('groups the rolls by the month they were shot in, as the core lists them', () => {
    const months = libraryMonths(view())!;
    expect(months.map((m) => [m.key, m.label, m.first, m.count])).toEqual([
      ['2026-09', 'Sep 2026', 0, 1],
      ['2026-08', 'Aug 2026', 1, 1],
      ['2026-07', 'Jul 2026', 2, 2],
      ['2026-06', 'Jun 2026', 4, 1],
      ['2026-05', 'May 2026', 5, 1],
    ]);
  });

  it('names the rolls without the date by the sort, and has none for the sorts that aren’t by a date', () => {
    const sorted = (sort: 'shot' | 'scan' | 'name', months: LibraryView['months']): LibraryView => ({
      ...view()!,
      query: { ...view()!.query, sort },
      months,
    });
    const dated = [
      { month: { year: 2026, month: 9 }, rolls: 1 },
      { month: null, rolls: 2 },
    ];
    expect(libraryMonths(sorted('shot', dated))!.map((m) => [m.label, m.first, m.count])).toEqual([
      ['Sep 2026', 0, 1],
      ['No shot date', 1, 2],
    ]);
    expect(libraryMonths(sorted('scan', dated))!.map((m) => m.label)).toEqual(['Sep 2026', 'No scan date']);
    expect(libraryMonths(sorted('name', null))).toBeNull();
  });

  it('finds a roll’s month, and wants the rail only for a long library over several months', () => {
    const months = libraryMonths(view())!;
    expect([0, 1, 2, 3, 4, 5].map((i) => monthOf(months, i))).toEqual([0, 1, 2, 2, 3, 4]);
    expect(wantsRail(months, 6)).toBe(false);
    expect(wantsRail(months, 11)).toBe(true);
    expect(wantsRail(months.slice(0, 1), 50)).toBe(false);
    expect(wantsRail(null, 50)).toBe(false);
  });
});
