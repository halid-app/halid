import { describe, expect, it } from 'vitest';
import type { FormatSpec } from './formats';
import type { Month } from './months';
import {
  bandOf,
  bandsNear,
  pageWidths,
  rollSpan,
  rowMonths,
  scrollToShow,
  scrollToTop,
  sleeveRows,
  sleeveRowsOf,
  sleeveRowStep,
  sleevesLayout,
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
const row = (sp: boolean, tight = false): StripRow => ({ format: format(sp), tight });
const month = (first: number, count: number): Month => ({ key: '', label: '', first, count });

describe('the strips view', () => {
  // As Chrome lays out the sample library (1440 × 900): 35mm, 35mm, a day of two 120 rolls, 35mm.
  const rows = [row(true), row(true), row(false), row(false, true), row(true)];

  it('places each roll under the last, as the rows draw themselves', () => {
    const layout = stripsLayout(rows);
    expect(layout.bands.map((b) => [b.top, b.height])).toEqual([
      [8, 180],
      [188, 180],
      [368, 195],
      [563, 191], // shot the same day: closer
      [754, 180],
    ]);
    expect(layout.total).toBe(754 + 180 + 40);
  });

  it('puts each month’s heading over its first roll', () => {
    const layout = stripsLayout(rows, [month(0, 1), month(1, 1), month(2, 2), month(4, 1)]);
    expect(layout.bands.map((b) => [b.top, b.height, b.month])).toEqual([
      [8, 26, 0],
      [34, 178, null], // under its heading: closer
      [212, 26, 1],
      [238, 178, null],
      [416, 26, 2],
      [442, 193, null],
      [635, 191, null],
      [826, 26, 3],
      [852, 178, null],
    ]);
    expect(layout.rollBand).toEqual([1, 3, 5, 6, 8]);
    expect(rollSpan(layout, 2)).toEqual([4, 5]);
    expect(rollSpan(layout, 3)).toEqual([6, 6]);
  });
});

describe('the sleeves view', () => {
  // 36 frames of 35mm, six a strip; 12 of 6×6, three a strip.
  const [W35, W120] = pageWidths(
    [
      { format: format(true), frames: 36 },
      { format: format(false), frames: 12 },
    ],
    1440,
  );
  const mixed = [W35, W35, W120, W120, W35, W35, W35];

  it('makes each page as wide as its film at one height, no wider than the row', () => {
    expect(W35).toBeCloseTo(340.5, 2);
    expect(W120).toBeCloseTo(206.25, 2);
    expect(pageWidths([{ format: format(true), frames: 36 }], 300)).toEqual([252]);
  });

  it('fills each row with as many pages as it holds', () => {
    expect(sleeveRowsOf(mixed, 1440).map((r) => [r.first, r.count])).toEqual([
      [0, 4],
      [4, 3],
    ]);
    const layout = sleevesLayout(mixed, 1440);
    expect(layout.columns).toBe(4);
    // The page, its border round the film, then the caption's two lines.
    expect(layout.bands.map((b) => [b.top, b.height])).toEqual([
      [28, 346],
      [28 + 346 + 32, 346],
    ]);
    expect(bandOf(layout, 5)).toBe(1);
    expect(sleevesLayout([], 1440).bands).toEqual([]);
  });

  it('steps to the page whose middle is nearest across in the row below or above, and stays at the ends', () => {
    expect(sleeveRowStep(mixed, 1440, 1, 1)).toBe(5);
    expect(sleeveRowStep(mixed, 1440, 2, 1)).toBe(6);
    expect(sleeveRowStep(mixed, 1440, 3, 1)).toBe(6);
    expect(sleeveRowStep(mixed, 1440, 6, -1)).toBe(2);
    expect(sleeveRowStep(mixed, 1440, 0, -1)).toBe(0);
    expect(sleeveRowStep(mixed, 1440, 5, 1)).toBe(5);
  });

  it('names the months that start in a row over their pages, with room for it', () => {
    // Three 35mm pages across: a month of four rolls, then one of three.
    const months = [month(0, 4), month(4, 3)];
    const seven = Array.from({ length: 7 }, () => W35);
    const layout = sleevesLayout(seven, 1440, months);
    const plain = sleevesLayout(seven, 1440).bands;
    expect(layout.bands.map((b) => [b.first, b.count])).toEqual([
      [0, 3],
      [3, 3],
      [6, 1],
    ]);
    expect(layout.bands[0].height).toBeCloseTo(plain[0].height + 30, 5);
    expect(layout.bands[1].height).toBeCloseTo(plain[1].height + 30, 5);
    expect(layout.bands[2].height).toBeCloseTo(plain[2].height, 5);
    expect(rowMonths(months, 0, 3)).toEqual([{ month: 0, from: 0, to: 3, starts: true }]);
    expect(rowMonths(months, 3, 3)).toEqual([
      { month: 0, from: 0, to: 1, starts: false },
      { month: 1, from: 1, to: 3, starts: true },
    ]);
    expect(rowMonths(null, 0, 3)).toEqual([]);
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
    expect(scrollToShow(layout, [10, 10], b.top - 100, 800)).toBeNull();
    expect(scrollToShow(layout, [10, 10], b.top + 50, 800)).toBe(b.top - 8);
    expect(scrollToShow(layout, [10, 10], 0, 800)).toBe(b.top + b.height + 8 - 800);
    expect(scrollToShow(layout, [0, 0], 500, 800)).toBe(0);
    expect(scrollToShow(layout, [499, 499], 0, 800)).toBe(layout.total - 800);
  });

  it('puts a band at the top, as far as the list goes', () => {
    expect(scrollToTop(layout, 10, 800)).toBe(layout.bands[10].top - 8);
    expect(scrollToTop(layout, 0, 800)).toBe(0);
    expect(scrollToTop(layout, 499, 800)).toBe(layout.total - 800);
  });
});
