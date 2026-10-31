// Where everything sits in the library's two views (FR-LIB-07, -08), so a
// library of any size draws only what's near the screen (NFR-PERF-08). The
// rows draw themselves with these measures, so where the model puts a row
// is where it is: keys can scroll to a roll that isn't drawn yet.
import type { FormatSpec } from './formats';
import type { Month } from './months';
import type { FrameSummary } from './rolls';

/** The strips view, in CSS pixels. */
const STRIPS = {
  /** The list's own padding. */
  padTop: 8,
  padBottom: 40,
  /** A month's heading, over its first roll (sorted by a date). */
  heading: 26,
  /** Above a roll; less under its month's heading, and above another roll of the same day. */
  gap: 12,
  gapHeaded: 10,
  gapTight: 8,
  /** The roll's name, its details and its progress. */
  header: 28,
  /** Under the strip. */
  underStrip: 10,
  padBelow: 4,
} as const;

/**
 * A strip of thumbnails: sprocket bands (35mm) or a plain edge (120) round
 * the frames, then the edge print. A 120 strip sits `plainLead` lower in its
 * row.
 */
export const THUMB_STRIP = { sprockets: 13, plainEdge: 8, edgePrint: 16, plainLead: 5 } as const;

/** The sleeves view: pages at least `min` wide fill each row of the grid. */
export const SLEEVES = {
  min: 340,
  gapX: 28,
  gapY: 32,
  padX: 24,
  padTop: 28,
  padBottom: 48,
  /** Over a row where a month starts: its name, over its pages. */
  label: 30,
  /** A page's width over its height. */
  aspect: 1.2,
  /** The name and progress under each page. */
  caption: 17,
  captionGap: 10,
} as const;

/** A thumbnail's size in a library strip: 35mm's are smaller, so a strip shows more. */
export function stripThumb(format: FormatSpec) {
  const height = format.sp ? 84 : 112;
  return { width: Math.round(height * format.ar), height, gap: format.sp ? 8 : 12 };
}

/** A strip of a roll's thumbnails, top to bottom. */
function thumbStripHeight(format: FormatSpec) {
  const edges = format.sp ? 2 * THUMB_STRIP.sprockets : THUMB_STRIP.plainEdge;
  return edges + stripThumb(format).height + THUMB_STRIP.edgePrint;
}

/** A band of the list: a month's heading (strips), or rolls (one in strips, a row of pages in sleeves). */
export interface Band {
  top: number;
  height: number;
  /** The month it heads, or null. */
  month: number | null;
  /** Its rolls, from `first`; a heading has none. */
  first: number;
  count: number;
}

export interface LibraryLayout {
  bands: Band[];
  /** Rolls per band, at most. */
  columns: number;
  /** The whole list's height. */
  total: number;
  /** The band each roll is in. */
  rollBand: number[];
}

/** What places a roll in the strips view. */
export interface StripRow {
  format: FormatSpec;
  /** Shot the same day as the roll above (sorted by shot date). */
  tight: boolean;
  /** Just under its month's heading. */
  headed?: boolean;
}

/** A roll's row in the strips view, top to bottom. */
export function stripRowParts({ format, tight, headed = false }: StripRow) {
  return {
    gap: headed ? STRIPS.gapHeaded : tight ? STRIPS.gapTight : STRIPS.gap,
    header: STRIPS.header,
    lead: format.sp ? 0 : THUMB_STRIP.plainLead,
    strip: thumbStripHeight(format) + STRIPS.underStrip,
    below: STRIPS.padBelow,
  };
}

/** Bands from `top` down: a layout as it's built. */
function stack(top: number) {
  const bands: Band[] = [];
  const rollBand: number[] = [];
  return {
    bands,
    rollBand,
    get top() {
      return top;
    },
    add(height: number, month: number | null, first: number, count: number, below = 0) {
      for (let i = 0; i < count; i++) rollBand.push(bands.length);
      bands.push({ top, height, month, first, count });
      top += height + below;
    },
  };
}

export function stripsLayout(rows: readonly StripRow[], months: readonly Month[] | null = null): LibraryLayout {
  const list = stack(STRIPS.padTop);
  let m = 0;
  rows.forEach((row, i) => {
    const headed = months?.[m]?.first === i;
    if (headed) list.add(STRIPS.heading, m++, i, 0);
    const p = stripRowParts({ ...row, headed });
    list.add(p.gap + p.header + p.lead + p.strip + p.below, null, i, 1);
  });
  return { bands: list.bands, columns: 1, total: list.top + STRIPS.padBottom, rollBand: list.rollBand };
}

/** How many pages fit across `width`, the list's inner width. */
export const sleeveColumns = (width: number) =>
  Math.max(1, Math.floor((width - 2 * SLEEVES.padX + SLEEVES.gapX) / (SLEEVES.min + SLEEVES.gapX)));

/** A page's width when the list is `width` wide. */
export function sleeveWidth(width: number) {
  const n = sleeveColumns(width);
  return (width - 2 * SLEEVES.padX - (n - 1) * SLEEVES.gapX) / n;
}

/** The months in a row of pages, `first` on: the columns each spans, and whether it starts there. */
export function rowMonths(months: readonly Month[] | null, first: number, count: number) {
  return (months ?? []).flatMap((m, month) => {
    const from = Math.max(m.first, first);
    const to = Math.min(m.first + m.count, first + count);
    return from < to ? [{ month, from: from - first, to: to - first, starts: m.first >= first }] : [];
  });
}

/** The sleeves view: a row where a month starts has its name over the month's pages. */
export function sleevesLayout(count: number, width: number, months: readonly Month[] | null = null): LibraryLayout {
  const columns = sleeveColumns(width);
  const height = sleeveWidth(width) / SLEEVES.aspect + SLEEVES.captionGap + SLEEVES.caption;
  const list = stack(SLEEVES.padTop);
  for (let first = 0; first < count; first += columns) {
    const n = Math.min(columns, count - first);
    const label = rowMonths(months, first, n).some((m) => m.starts) ? SLEEVES.label : 0;
    list.add(label + height, null, first, n, SLEEVES.gapY);
  }
  const last = list.bands.at(-1);
  const end = last ? last.top + last.height : SLEEVES.padTop;
  return { bands: list.bands, columns, total: end + SLEEVES.padBottom, rollBand: list.rollBand };
}

export const bandOf = (layout: LibraryLayout, roll: number) => layout.rollBand[roll] ?? 0;

/** A roll's bands: its own, from its month's heading when that's just above it. */
export function rollSpan(layout: LibraryLayout, roll: number): [number, number] {
  const band = bandOf(layout, roll);
  return [layout.bands[band - 1]?.count === 0 ? band - 1 : band, band];
}

/** The first band whose bottom is below `y`. */
function firstBelow(bands: readonly Band[], y: number) {
  let lo = 0;
  let hi = bands.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (bands[mid].top + bands[mid].height <= y) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/**
 * The bands to draw, `[first, last]`, when the view shows `top` to
 * `top + height`: those on screen and `overscan` pixels either side. Empty
 * (`last < first`) for an empty list.
 */
export function bandsNear(layout: LibraryLayout, top: number, height: number, overscan: number): [number, number] {
  const { bands } = layout;
  const first = firstBelow(bands, top - overscan);
  let last = first;
  while (last + 1 < bands.length && bands[last + 1].top < top + height + overscan) last++;
  return bands.length ? [first, Math.min(last, bands.length - 1)] : [0, -1];
}

/**
 * Where the view scrolls to show bands `from` to `to` whole, `margin` pixels
 * clear of the view's edge (the first and last bands, with the list's own
 * padding), or null if it shows them.
 */
export function scrollToShow(
  layout: LibraryLayout,
  [from, to]: [number, number],
  top: number,
  height: number,
  margin = 8,
): number | null {
  const a = layout.bands[from];
  const b = layout.bands[to];
  if (!a || !b) return null;
  const above = from === 0 ? 0 : a.top - margin;
  const below = to === layout.bands.length - 1 ? layout.total : b.top + b.height + margin;
  if (above < top) return above;
  if (below > top + height) return Math.max(0, Math.min(above, below - height));
  return null;
}

/** Where the view scrolls to put band `from` at its top, `margin` pixels clear, as far as the list goes. */
export function scrollToTop(layout: LibraryLayout, from: number, height: number, margin = 8): number {
  const a = layout.bands[from];
  if (!a || from === 0) return 0;
  return Math.max(0, Math.min(a.top - margin, layout.total - height));
}

/** A roll's frames cut into sleeve rows, padded so short rows keep their width. */
export function sleeveRows(frames: readonly FrameSummary[], per: number) {
  const rows: { frames: { f: FrameSummary; i: number }[]; pads: number }[] = [];
  for (let k = 0; k < frames.length; k += per) {
    const chunk = frames.slice(k, k + per).map((f, j) => ({ f, i: k + j }));
    rows.push({ frames: chunk, pads: per - chunk.length });
  }
  return rows;
}
