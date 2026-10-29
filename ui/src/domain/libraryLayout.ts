// Where everything sits in the library's two views (FR-LIB-07, -08), so a
// library of any size draws only what's near the screen (NFR-PERF-08). The
// rows draw themselves with these measures, so where the model puts a row
// is where it is: keys can scroll to a roll that isn't drawn yet.
import type { FormatSpec } from './formats';
import type { FrameSummary } from './rolls';

/** The strips view, in CSS pixels. */
const STRIPS = {
  /** The list's own padding. */
  padTop: 8,
  padBottom: 40,
  /** A day's heading, over its first roll (sorted by shot date). */
  dayHeading: 35,
  /** Above a roll; less above another roll of the same day. */
  gap: 18,
  gapGrouped: 8,
  /** The roll's name, its details and its progress. */
  header: 28,
  /** Under the strip. */
  underStrip: 10,
  padBelow: 4,
} as const;

/**
 * A strip of thumbnails: sprocket bands (35mm) or a plain edge (120) round
 * the frames, then the edge print. A 120 strip sits `plainLead` lower in its
 * row, as v6 draws it.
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

/** A band of the list: one roll in strips, one row of pages in sleeves. */
export interface Band {
  top: number;
  height: number;
}

export interface LibraryLayout {
  bands: Band[];
  /** Rolls per band. */
  columns: number;
  /** The whole list's height. */
  total: number;
}

/** What places a roll in the strips view. */
export interface StripRow {
  format: FormatSpec;
  dayHeading: boolean;
  grouped: boolean;
}

/** A roll's row in the strips view, its day's heading included, top to bottom. */
export function stripRowParts({ format, dayHeading, grouped }: StripRow) {
  return {
    heading: dayHeading ? STRIPS.dayHeading : 0,
    gap: grouped && !dayHeading ? STRIPS.gapGrouped : STRIPS.gap,
    header: STRIPS.header,
    lead: format.sp ? 0 : THUMB_STRIP.plainLead,
    strip: thumbStripHeight(format) + STRIPS.underStrip,
    below: STRIPS.padBelow,
  };
}

export function stripsLayout(rows: readonly StripRow[]): LibraryLayout {
  let top = STRIPS.padTop;
  const bands = rows.map((row) => {
    const p = stripRowParts(row);
    const height = p.heading + p.gap + p.header + p.lead + p.strip + p.below;
    const band = { top, height };
    top += height;
    return band;
  });
  return { bands, columns: 1, total: top + STRIPS.padBottom };
}

/** How many pages fit across `width`, the list's inner width. */
export const sleeveColumns = (width: number) =>
  Math.max(1, Math.floor((width - 2 * SLEEVES.padX + SLEEVES.gapX) / (SLEEVES.min + SLEEVES.gapX)));

/** A page's width when the list is `width` wide. */
export function sleeveWidth(width: number) {
  const n = sleeveColumns(width);
  return (width - 2 * SLEEVES.padX - (n - 1) * SLEEVES.gapX) / n;
}

export function sleevesLayout(count: number, width: number): LibraryLayout {
  const columns = sleeveColumns(width);
  const height = sleeveWidth(width) / SLEEVES.aspect + SLEEVES.captionGap + SLEEVES.caption;
  const n = Math.ceil(count / columns);
  const bands = Array.from({ length: n }, (_, r) => ({ top: SLEEVES.padTop + r * (height + SLEEVES.gapY), height }));
  const end = n ? bands[n - 1].top + height : SLEEVES.padTop;
  return { bands, columns, total: end + SLEEVES.padBottom };
}

/** The band a roll is in. */
export const bandOf = (layout: LibraryLayout, roll: number) => Math.floor(roll / layout.columns);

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
 * Where the view scrolls to show a band whole, `margin` pixels clear of the
 * view's edge (the first and last bands, with the list's own padding), or
 * null if it shows it.
 */
export function scrollToShow(
  layout: LibraryLayout,
  band: number,
  top: number,
  height: number,
  margin = 8,
): number | null {
  const b = layout.bands[band];
  if (!b) return null;
  const above = band === 0 ? 0 : b.top - margin;
  const below = band === layout.bands.length - 1 ? layout.total : b.top + b.height + margin;
  if (above < top) return above;
  if (below > top + height) return Math.max(0, Math.min(above, below - height));
  return null;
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
