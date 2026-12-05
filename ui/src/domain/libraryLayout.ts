// Every row's place in the library's views, so only rows near the screen draw (NFR-PERF-08).
import type { FormatSpec } from './formats';
import type { Month } from './months';
import type { FrameSummary } from './rolls';

/** The strips view, in CSS pixels. */
const STRIPS = {
  padTop: 8,
  padBottom: 40,
  heading: 26,
  /** Above a roll; less under its month's heading, and above another roll of the same day. */
  gap: 12,
  gapHeaded: 10,
  gapTight: 8,
  header: 28,
  underStrip: 10,
  padBelow: 4,
} as const;

/** Sprocket bands (35mm) or a plain edge (120) round the frames, then the edge print; 120 sits `plainLead` lower. */
export const THUMB_STRIP = { sprockets: 13, plainEdge: 8, edgePrint: 16, plainLead: 5 } as const;

/** The sleeves view: every page's film at one height, each page as wide as its own film, rows filled left to right. */
export const SLEEVES = {
  gapX: 28,
  gapY: 32,
  padX: 24,
  padTop: 28,
  padBottom: 48,
  label: 30,
  film: 280,
  /** Round the film, inside the page's border. */
  pad: 10,
  /** A strip's black round its frames, between strips, and between frames. */
  stripPad: 4,
  stripGap: 7,
  thumbGap: 3,
  /** Two lines: the name, then the dates and progress. */
  caption: 36,
  captionGap: 8,
} as const;

/** A page's width with its border, its strips stacked `SLEEVES.film` high; no wider than the row. */
function pageWidth(format: FormatSpec, frames: number, room: number) {
  const { film, pad, stripPad, stripGap, thumbGap } = SLEEVES;
  const strips = Math.max(1, Math.ceil(frames / format.per));
  const thumbHeight = (film - (strips - 1) * stripGap) / strips - 2 * stripPad;
  const filmWidth = format.per * thumbHeight * format.ar + (format.per - 1) * thumbGap + 2 * stripPad;
  return Math.min(room, filmWidth + 2 * (pad + 1));
}

/** Every page's width, for a view `width` wide. */
export const pageWidths = (pages: readonly { format: FormatSpec; frames: number }[], width: number) =>
  pages.map((p) => pageWidth(p.format, p.frames, width - 2 * SLEEVES.padX));

/** A page's height with its border. */
const PAGE_HEIGHT = SLEEVES.film + 2 * (SLEEVES.pad + 1);

/** The pages' rows, from their widths: as many pages as the view holds, left to right, at least one. */
export function sleeveRowsOf(widths: readonly number[], width: number) {
  const room = width - 2 * SLEEVES.padX;
  const rows: { first: number; count: number; widths: number[] }[] = [];
  let used = 0;
  widths.forEach((w, i) => {
    const row = rows.at(-1);
    if (row && used + SLEEVES.gapX + w <= room) {
      row.count++;
      row.widths.push(w);
      used += SLEEVES.gapX + w;
    } else {
      rows.push({ first: i, count: 1, widths: [w] });
      used = w;
    }
  });
  return rows;
}

/** `j` / `k` in sleeves: the page in the row below or above whose middle is nearest across; the same one at either end. */
export function sleeveRowStep(widths: readonly number[], width: number, at: number, direction: 1 | -1) {
  const rows = sleeveRowsOf(widths, width);
  const r = rows.findIndex((row) => at < row.first + row.count);
  const to = rows[r + direction];
  if (r < 0 || !to) return at;
  const middles = (row: (typeof rows)[number]) => {
    let x = 0;
    return row.widths.map((w) => {
      const m = x + w / 2;
      x += w + SLEEVES.gapX;
      return m;
    });
  };
  const here = middles(rows[r])[at - rows[r].first];
  const there = middles(to);
  const j = there.reduce((best, m, k) => (Math.abs(m - here) < Math.abs(there[best] - here) ? k : best), 0);
  return to.first + j;
}

/** A thumbnail's size in a library strip: 35mm's are smaller, so a strip shows more. */
export function stripThumb(format: FormatSpec) {
  const height = format.sp ? 84 : 112;
  return { width: Math.round(height * format.ar), height, gap: format.sp ? 8 : 12 };
}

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
  total: number;
  rollBand: number[];
}

export interface StripRow {
  format: FormatSpec;
  /** Shot the same day as the roll above (sorted by shot date). */
  tight: boolean;
  /** Just under its month's heading. */
  headed?: boolean;
}

export function stripRowParts({ format, tight, headed = false }: StripRow) {
  return {
    gap: headed ? STRIPS.gapHeaded : tight ? STRIPS.gapTight : STRIPS.gap,
    header: STRIPS.header,
    lead: format.sp ? 0 : THUMB_STRIP.plainLead,
    strip: thumbStripHeight(format) + STRIPS.underStrip,
    below: STRIPS.padBelow,
  };
}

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

/** The months in a row of pages, `first` on: the pages each spans, and whether it starts there. */
export function rowMonths(months: readonly Month[] | null, first: number, count: number) {
  return (months ?? []).flatMap((m, month) => {
    const from = Math.max(m.first, first);
    const to = Math.min(m.first + m.count, first + count);
    return from < to ? [{ month, from: from - first, to: to - first, starts: m.first >= first }] : [];
  });
}

/** The sleeves view, from the pages' widths: a row where a month starts has its name over the month's pages. */
export function sleevesLayout(
  widths: readonly number[],
  width: number,
  months: readonly Month[] | null = null,
): LibraryLayout {
  const height = PAGE_HEIGHT + SLEEVES.captionGap + SLEEVES.caption;
  const list = stack(SLEEVES.padTop);
  let columns = 1;
  for (const { first, count } of sleeveRowsOf(widths, width)) {
    columns = Math.max(columns, count);
    const label = rowMonths(months, first, count).some((m) => m.starts) ? SLEEVES.label : 0;
    list.add(label + height, null, first, count, SLEEVES.gapY);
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

/** The bands on screen and `overscan` pixels either side; `last < first` for an empty list. */
export function bandsNear(layout: LibraryLayout, top: number, height: number, overscan: number): [number, number] {
  const { bands } = layout;
  const first = firstBelow(bands, top - overscan);
  let last = first;
  while (last + 1 < bands.length && bands[last + 1].top < top + height + overscan) last++;
  return bands.length ? [first, Math.min(last, bands.length - 1)] : [0, -1];
}

/** Where the view scrolls to show bands `from` to `to` whole, `margin` pixels clear; null if it shows them. */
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
export function sleeveRows<T = FrameSummary>(frames: readonly T[], per: number) {
  const rows: { frames: { f: T; i: number }[]; pads: number }[] = [];
  for (let k = 0; k < frames.length; k += per) {
    const chunk = frames.slice(k, k + per).map((f, j) => ({ f, i: k + j }));
    rows.push({ frames: chunk, pads: per - chunk.length });
  }
  return rows;
}
