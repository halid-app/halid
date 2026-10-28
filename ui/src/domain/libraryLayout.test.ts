import { describe, expect, it } from 'vitest';
import type { FormatSpec } from './formats';
import {
  bandOf,
  bandsNear,
  scrollToShow,
  sleeveColumns,
  sleeveRows,
  sleevesLayout,
  sleeveWidth,
  stripsLayout,
  type StripRow,
} from './libraryLayout';

const format = (sp: boolean): FormatSpec => ({
  per: sp ? 6 : 3,
  ar: sp ? 1.5 : 1,
  sp,
  film: null,
  label: '',
  short: '',
});
const row = (sp: boolean, dayHeading = false, grouped = false): StripRow => ({
  format: format(sp),
  dayHeading,
  grouped,
});

describe('the strips view', () => {
  it('places each roll under the last, as the rows draw themselves', () => {
    // As Chrome lays out the sample library (1440 × 900): 35mm, a day of two 120 rolls, 35mm.
    const layout = stripsLayout([row(true), row(true), row(false, true, true), row(false, false, true), row(true)]);
    expect(layout.bands.map((b) => [b.top, b.height])).toEqual([
      [8, 186],
      [194, 186],
      [380, 236], // the day's heading (35), then 201
      [616, 191],
      [807, 186],
    ]);
    expect(layout.total).toBe(807 + 186 + 40);
  });
});

describe('the sleeves view', () => {
  it('fits as many pages across as the grid would', () => {
    expect(sleeveColumns(1440)).toBe(3);
    expect(sleeveColumns(1430)).toBe(3);
    expect(sleeveColumns(1100)).toBe(2);
    expect(sleeveColumns(200)).toBe(1);
    expect(sleeveWidth(1440)).toBeCloseTo(445.33, 2);
  });

  it('places rows of pages', () => {
    const layout = sleevesLayout(7, 1440);
    expect(layout.columns).toBe(3);
    expect(layout.bands).toHaveLength(3);
    expect(layout.bands[0].top).toBe(28);
    expect(layout.bands[0].height).toBeCloseTo(398.1, 1);
    expect(layout.bands[1].top).toBeCloseTo(28 + 398.1 + 32, 1);
    expect(bandOf(layout, 6)).toBe(2);
    expect(sleevesLayout(0, 1440).bands).toEqual([]);
  });

  it('cuts a roll’s frames into a page’s rows, the last padded to keep its width', () => {
    const frames = Array.from({ length: 8 }, (_, i) => ({
      id: `f${i}`,
      index: i + 1,
      state: 'auto' as const,
      look: '',
    }));
    const rows = sleeveRows(frames, 3);
    expect(rows.map((r) => [r.frames.map(({ i }) => i), r.pads])).toEqual([
      [[0, 1, 2], 0],
      [[3, 4, 5], 0],
      [[6, 7], 1],
    ]);
  });
});

describe('what to draw, and where to scroll', () => {
  const layout = stripsLayout(Array.from({ length: 500 }, () => row(true)));

  it('draws the bands on screen and a screen either side', () => {
    expect(bandsNear(layout, 0, 800, 800)).toEqual([0, 8]);
    const [first, last] = bandsNear(layout, 50_000, 800, 800);
    expect(layout.bands[first].top + layout.bands[first].height).toBeGreaterThan(50_000 - 800);
    expect(layout.bands[first - 1].top + layout.bands[first - 1].height).toBeLessThanOrEqual(50_000 - 800);
    expect(layout.bands[last].top).toBeLessThan(50_800 + 800);
    expect(layout.bands[last + 1].top).toBeGreaterThanOrEqual(50_800 + 800);
    expect(bandsNear(stripsLayout([]), 0, 800, 800)).toEqual([0, -1]);
  });

  it('scrolls only as far as the selection needs, and to the very ends for the first and last', () => {
    const b = layout.bands[10];
    expect(scrollToShow(layout, 10, b.top - 100, 800)).toBeNull();
    expect(scrollToShow(layout, 10, b.top + 50, 800)).toBe(b.top - 8);
    expect(scrollToShow(layout, 10, 0, 800)).toBe(b.top + b.height + 8 - 800);
    expect(scrollToShow(layout, 0, 500, 800)).toBe(0);
    expect(scrollToShow(layout, 499, 0, 800)).toBe(layout.total - 800);
  });
});
