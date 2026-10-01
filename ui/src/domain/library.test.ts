import { describe, expect, it } from 'vitest';
import { filterPalette, paletteItems } from '../commands/palette';
import { seedRolls } from '../mock/seed';
import { FACETS, libraryList, type FacetKey, type LibraryQuery } from './library';

const rolls = seedRolls();
const base: LibraryQuery = { search: '', filters: {}, sort: 'shot' };
const ids = (q: Partial<LibraryQuery>) => libraryList(rolls, { ...base, ...q }).map((r) => r.id);
const optionLabels = (key: FacetKey, from = rolls) =>
  FACETS.find((f) => f.key === key)!
    .options(from)
    .map((o) => o.label);

describe('sort orders', () => {
  it('shot date: newest first, same-day rolls latest first', () => {
    expect(ids({})).toEqual(['cs', 'pt', 'hp2', 'hp', 'tx']);
  });

  it('scan date, stock and name, with ties by shot date', () => {
    expect(ids({ sort: 'scan' })[0]).toBe('cs');
    expect(ids({ sort: 'stock' })).toEqual(['cs', 'hp2', 'hp', 'pt', 'tx']);
    expect(ids({ sort: 'name' })[0]).toBe('cs');
  });
});

describe('search', () => {
  it('looks in names, stocks, cameras, lenses and notes', () => {
    expect(ids({ search: 'hasselblad' })).toEqual(['hp']);
    expect(ids({ search: 'HP5' })).toEqual(['hp2', 'hp']);
    expect(ids({ search: 'summicron' })).toEqual(['cs']);
    expect(ids({ search: 'rotterdam' })).toEqual(['cs']);
  });

  it('every word must match, each in any field', () => {
    expect(ids({ search: 'hp5 rolleiflex' })).toEqual(['hp2']);
    expect(ids({ search: 'hp5 leica' })).toEqual([]);
  });

  it('keeps the sort order, not the match rank', () => {
    expect(ids({ search: 'kodak' })).toEqual(['pt', 'tx']);
  });
});

describe('filters', () => {
  it('filter by process, format, status, stock, camera and year', () => {
    expect(ids({ filters: { process: 'B&W' } })).toEqual(['hp2', 'hp', 'tx']);
    expect(ids({ filters: { format: '120' } })).toEqual(['hp2', 'hp']);
    expect(ids({ filters: { status: 'offline' } })).toEqual(['tx']);
    expect(ids({ filters: { status: 'progress' } })).toEqual(['cs', 'hp2']);
    expect(ids({ filters: { stock: 'Kodak Portra 400' } })).toEqual(['pt']);
    expect(ids({ filters: { camera: 'Leica M6' } })).toEqual(['cs']);
    expect(ids({ filters: { year: '2025' } })).toEqual([]);
  });

  it('combine, and a value no roll has matches nothing', () => {
    expect(ids({ filters: { process: 'B&W', format: '35mm' } })).toEqual(['tx']);
    expect(ids({ filters: { camera: 'Pentax 67' } })).toEqual([]);
  });

  it('draws stocks, cameras and years from the library, without blanks', () => {
    expect(optionLabels('stock')).toEqual(['CineStill 400D', 'Ilford HP5 Plus', 'Kodak Portra 400', 'Kodak Tri-X 400']);
    expect(optionLabels('camera')[0]).toBe('Hasselblad 500C/M');
    const undated = { ...rolls[0], id: 'x', shotSort: '' };
    expect(optionLabels('year', [...rolls, undated])).toEqual(['2026']);
  });
});

describe('the palette uses the same filters and search', () => {
  const all = paletteItems(rolls, rolls[0]);
  const labels = all.map((c) => c.label);

  it('lists every filter option and sort order', () => {
    expect(labels).toContain('Filter status in progress');
    expect(labels).toContain('Filter stock Kodak Portra 400');
    expect(labels).toContain('Filter year 2026');
    expect(labels).toContain('Sort by scan date');
  });

  it('ranks matches: starts-with first, every word required', () => {
    expect(filterPalette(all, 'filter b&w', 'library').map((c) => c.label)).toEqual(['Filter process B&W']);
    expect(filterPalette(all, 'scan', 'library')[0].label).toMatch(/^Scan /);
  });
});
