// The library's labels; what each filter and sort matches is tested in halid-state.
import { describe, expect, it } from 'vitest';
import { filterPalette, paletteContext, paletteItems } from '../commands/palette';
import { useApp } from '../store/app';
import { useData } from '../store/data';
import {
  activeFilterCount,
  countText,
  DEFAULT_QUERY,
  FILTER_KEYS,
  filteringText,
  filterOptions,
  isFiltered,
  NO_FILTERS,
  SORT_KEYS,
} from './library';

const values = () => useData.getState().view!.values;

describe('the count and what is filtering', () => {
  it('counts in words, with thousands, and says when the list is filtered', () => {
    expect(countText(1, 1, 36, false)).toBe('1 roll · 36 frames');
    expect(countText(1200, 1200, 10800, false)).toBe('1,200 rolls · 10,800 frames');
    expect(countText(2, 6, 1, true)).toBe('2 of 6 rolls · 1 frame');
  });

  it('names the search and each filter on', () => {
    const q = { ...DEFAULT_QUERY, search: ' portra ', filters: { ...NO_FILTERS, process: 'bw' as const, year: 2026 } };
    expect(isFiltered(DEFAULT_QUERY)).toBe(false);
    expect(isFiltered({ ...DEFAULT_QUERY, search: 'x' })).toBe(true);
    expect(filteringText(q, values())).toBe('“portra” · Process: B&W · Year: 2026');
  });
});

describe('filters', () => {
  it('have a label for every filter and sort order the backend has', () => {
    expect(FILTER_KEYS).toEqual(Object.keys(DEFAULT_QUERY.filters));
    expect(SORT_KEYS).toEqual(['shot', 'scan', 'stock', 'name']);
    expect(activeFilterCount(NO_FILTERS)).toBe(0);
    expect(activeFilterCount({ ...NO_FILTERS, status: 'done', year: 2026 })).toBe(2);
  });

  it('draw stocks, cameras and years from the library', () => {
    expect(filterOptions('stock', values()).map((o) => o.label)).toEqual([
      'CineStill 400D',
      'Ilford HP5 Plus',
      'Kodak Gold 200',
      'Kodak Portra 400',
      'Kodak Tri-X 400',
    ]);
    expect(filterOptions('camera', values())[0].label).toBe('Hasselblad 500C/M');
    expect(filterOptions('year', values())).toEqual([{ value: 2026, label: '2026', phrase: undefined }]);
  });
});

describe('the palette uses the same filters', () => {
  const all = () => paletteItems(paletteContext(useApp.getState(), useData.getState()));
  const labels = () => all().map((c) => c.label);

  it('lists every filter option and sort order', () => {
    expect(labels()).toContain('Filter status in progress');
    expect(labels()).toContain('Filter stock Kodak Portra 400');
    expect(labels()).toContain('Filter year 2026');
    expect(labels()).toContain('Sort by scan date');
  });

  it('ranks matches: starts-with first, every word required', () => {
    expect(filterPalette(all(), 'filter b&w', 'library').map((c) => c.label)).toEqual(['Filter process B&W']);
    expect(filterPalette(all(), 'scan', 'library')[0].label).toMatch(/^Scan/);
  });

  it('goes to any of the library’s months, sorted by a date (FR-LIB-14)', () => {
    expect(filterPalette(all(), 'go to jul', 'library').map((c) => [c.label, c.args])).toEqual([
      ['Go to Jul 2026', { month: '2026-07' }],
    ]);
  });

  it('undo is the frame’s in Edit, none in Review, the library’s elsewhere', () => {
    const undo = (screen: 'library' | 'roll' | 'scan' | 'detail') => {
      // The palette offers what would run, on the page the app is on.
      useApp.setState({ screen });
      return paletteItems(paletteContext(useApp.getState(), useData.getState())).find((c) =>
        ['library.undo', 'frame.undo', 'mode.undo'].includes(c.command),
      )?.command;
    };
    expect([undo('library'), undo('roll'), undo('scan'), undo('detail')]).toEqual([
      'library.undo',
      'library.undo',
      undefined,
      'frame.undo',
    ]);
  });
});
