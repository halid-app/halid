// The samplers' rectangle (SPEC §10.2: the base eyedropper and Pick
// neutral): drawn, moved, grown and shrunk, always inside its view and in
// that view's normalised 0–1 coordinates.
import type { Crop } from '../backend/contract.gen';

/** A key's move or resize: half a percent of the view; ⇧ moves ten times as far. */
export const KEY_STEP = 0.005;
export const FAR = 10;
/** The smallest rectangle, so a click samples something. */
const MIN = 0.01;

/** The base eyedropper's zoom steps (`Ctrl =` / `Ctrl −`). */
const ZOOMS = [1, 2, 4, 8] as const;

export type Edge = 'left' | 'right' | 'up' | 'down';

/** The arrows: each one's key, the edge it pushes, and where it moves the rectangle, box or corner. */
export const ARROWS = [
  { key: 'Left', edge: 'left', dx: -1, dy: 0 },
  { key: 'Right', edge: 'right', dx: 1, dy: 0 },
  { key: 'Up', edge: 'up', dx: 0, dy: -1 },
  { key: 'Down', edge: 'down', dx: 0, dy: 1 },
] as const satisfies readonly { key: string; edge: Edge; dx: number; dy: number }[];

/** Four corners, TL, TR, BR, BL, normalised in their view. */
export type Quad = [[number, number], [number, number], [number, number], [number, number]];

const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));

/** A rectangle kept inside the view and at least the smallest size. */
function inside(r: Crop): Crop {
  const w = clamp(r.w, MIN, 1);
  const h = clamp(r.h, MIN, 1);
  return { x: clamp(r.x, 0, 1 - w), y: clamp(r.y, 0, 1 - h), w, h };
}

/** The rectangle spanned by two points, as a drag draws it. */
export function spanning(a: [number, number], b: [number, number]): Crop {
  const [x0, x1] = [Math.min(a[0], b[0]), Math.max(a[0], b[0])].map((v) => clamp(v, 0, 1));
  const [y0, y1] = [Math.min(a[1], b[1]), Math.max(a[1], b[1])].map((v) => clamp(v, 0, 1));
  return inside({ x: x0, y: y0, w: x1 - x0, h: y1 - y0 });
}

/** A rectangle of a size centred on a point, as a click places it. */
export const around = (p: [number, number], w: number, h: number): Crop =>
  inside({ x: p[0] - w / 2, y: p[1] - h / 2, w, h });

/** Moved by a fraction of the view, staying inside it. */
export const moved = (r: Crop, dx: number, dy: number): Crop => inside({ ...r, x: r.x + dx, y: r.y + dy });

/** One edge pushed out (`by` > 0) or pulled in (`by` < 0), the others staying put. */
export function resized(r: Crop, edge: Edge, by: number): Crop {
  const right = r.x + r.w;
  const bottom = r.y + r.h;
  switch (edge) {
    case 'left': {
      const x = clamp(r.x - by, 0, right - MIN);
      return { ...r, x, w: right - x };
    }
    case 'right':
      return { ...r, w: clamp(r.w + by, MIN, 1 - r.x) };
    case 'up': {
      const y = clamp(r.y - by, 0, bottom - MIN);
      return { ...r, y, h: bottom - y };
    }
    case 'down':
      return { ...r, h: clamp(r.h + by, MIN, 1 - r.y) };
  }
}

export function zoomed(zoom: number, inwards: boolean): number {
  const at = ZOOMS.findIndex((z) => z >= zoom);
  const i = clamp((at < 0 ? ZOOMS.length - 1 : at) + (inwards ? 1 : -1), 0, ZOOMS.length - 1);
  return ZOOMS[i];
}

/**
 * Where a view zoomed `zoom` times sits so the rectangle's centre is in the
 * middle, without showing past the view's edges: the visible part's top
 * left, in the view's normalised coordinates.
 */
export function zoomOrigin(r: Crop | null, zoom: number): [number, number] {
  const span = 1 / zoom;
  const centre = r ? [r.x + r.w / 2, r.y + r.h / 2] : [0.5, 0.5];
  return [clamp(centre[0] - span / 2, 0, 1 - span), clamp(centre[1] - span / 2, 0, 1 - span)];
}

/**
 * A zoomed view's origin (its visible part's top left) moved only as far as
 * keeps `p` in sight, a twentieth of the view in from its edges.
 */
export function inView(origin: readonly number[], p: readonly number[], zoom: number): [number, number] {
  const span = 1 / zoom;
  const margin = span / 20;
  const at = (k: number) => clamp(clamp(origin[k], p[k] - span + margin, p[k] - margin), 0, 1 - span);
  return [at(0), at(1)];
}

/**
 * Where the base eyedropper starts: on the film's edge above the frame, the
 * rebate as detection found it. `quad` is the frame's corners on its
 * capture, normalised.
 */
export function onRebate(quad: readonly (readonly [number, number])[] | null): Crop {
  if (!quad) return inside({ x: 0.46, y: 0.02, w: 0.08, h: 0.03 });
  const [tl, tr] = quad;
  const top = Math.min(tl[1], tr[1]);
  const cx = (tl[0] + tr[0]) / 2;
  // Just outside the frame's top edge: the rebate, before any sprocket
  // holes or the holder further out.
  const h = clamp(top * 0.3, MIN, 0.02);
  return around([cx, top - Math.min(0.025, top * 0.35)], 0.08, h);
}
