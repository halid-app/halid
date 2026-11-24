// Where the frame corners' loupe sits (§10.2): off every corner's handle and
// the light table's own controls, and clear of the corner it magnifies, so
// the spot it zooms in on stays in sight. It is layout in CSS pixels, all in
// one space, the capture's as the light table draws it.
import type { Crop } from '../backend/contract.gen';
import tokens from '../styles/design-tokens.json';

/** A rectangle in CSS pixels. */
export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** It magnifies 5×. */
export const LOUPE_ZOOM = 5;

/**
 * What the loupe shows of the capture, `at` (normalised to it) in its
 * middle, for a capture drawn `size` CSS pixels and a loupe `d` across:
 * `rect`, the part in sight, normalised to the capture and never past its
 * edges, and `px`, the device pixels that covers at the loupe's zoom. What
 * it asks for of the capture's full resolution.
 */
export function loupeRegion(
  at: readonly [number, number],
  size: { w: number; h: number },
  d: number,
  dpr: number,
): { rect: Crop; px: { w: number; h: number } } {
  const zoomed = { w: size.w * LOUPE_ZOOM, h: size.h * LOUPE_ZOOM };
  const span = (c: number, across: number) => [Math.max(0, c - d / 2 / across), Math.min(1, c + d / 2 / across)];
  const [[x0, x1], [y0, y1]] = [span(at[0], zoomed.w), span(at[1], zoomed.h)];
  const rect = { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
  return {
    rect,
    px: {
      w: Math.max(1, Math.round(rect.w * zoomed.w * dpr)),
      h: Math.max(1, Math.round(rect.h * zoomed.h * dpr)),
    },
  };
}

/** Its diameters, largest first: the design's, and smaller only where no spot is free at a larger one. */
const SIZES = [1, 0.75, 0.5].map((f) => Math.round(tokens.size.loupe * f));

/**
 * Where it may sit, in the order they're tried, as fractions of the way it
 * can move across and down the room: the light table's corners, top right
 * first as the design has it, then the middles of its edges, then its centre.
 */
export const LOUPE_SPOTS = [
  [1, 0],
  [0, 0],
  [1, 1],
  [0, 1],
  [0.5, 0],
  [0.5, 1],
  [0, 0.5],
  [1, 0.5],
  [0.5, 0.5],
] as const satisfies readonly (readonly [number, number])[];

/** From the room's edges. */
const MARGIN = 12;
/** The least room between its ring and anything it keeps off. */
const GAP = 8;
/**
 * How much more than `GAP` a larger size must have before the loupe grows
 * back, so a handle dragged along the line doesn't make it flicker.
 */
const HYSTERESIS = 16;

export interface LoupeLayout {
  /** Where it may sit: the whole light table. */
  room: Rect;
  /** The corners' handles. */
  handles: readonly Rect[];
  /** The handle it magnifies: that corner and what the loupe shows round it stay in sight. */
  selected: number;
  /** The light table's own controls over the view. */
  controls: readonly Rect[];
}

/** A spot and a size, by their place in the tables: what's kept from one layout to the next. */
export interface LoupeSpot {
  spot: number;
  size: number;
}

/** Where the loupe is drawn: its spot and size, its top left and its diameter. */
export interface LoupePlace extends LoupeSpot {
  x: number;
  y: number;
  d: number;
}

/** From a point to a rectangle; 0 inside it. */
const distance = ([px, py]: [number, number], r: Rect) =>
  Math.hypot(Math.max(r.x - px, 0, px - r.x - r.w), Math.max(r.y - py, 0, py - r.y - r.h));

/** The loupe at a spot and size, if it fits in the room with `gap` round it. */
function at(layout: LoupeLayout, { spot, size }: LoupeSpot, gap: number): LoupePlace | null {
  const { room, handles, selected, controls } = layout;
  const d = SIZES[size];
  const across = room.w - 2 * MARGIN - d;
  const down = room.h - 2 * MARGIN - d;
  if (across < 0 || down < 0) return null;
  const [fx, fy] = LOUPE_SPOTS[spot];
  const x = Math.round(room.x + MARGIN + fx * across);
  const y = Math.round(room.y + MARGIN + fy * down);
  const r = d / 2;
  const centre: [number, number] = [x + r, y + r];
  const clear = [...handles, ...controls].every((k) => distance(centre, k) >= r + gap);
  // What it shows of the view round the corner, at its zoom.
  const h = handles[selected];
  const seen = { x: h.x + h.w / 2, y: h.y + h.h / 2, w: 0, h: 0 };
  const sees = distance(centre, seen) >= r + r / LOUPE_ZOOM + gap;
  return clear && sees ? { spot, size, x, y, d } : null;
}

/** The first spot free at the largest size that has one, of the sizes before `below`. */
function first(layout: LoupeLayout, gap: number, below = SIZES.length): LoupePlace | null {
  for (let size = 0; size < below; size++)
    for (let spot = 0; spot < LOUPE_SPOTS.length; spot++) {
      const place = at(layout, { spot, size }, gap);
      if (place) return place;
    }
  return null;
}

/**
 * Where the loupe goes. It keeps its spot (`kept`) while that spot is free,
 * so it never moves while nothing is under it; it grows back only with
 * `HYSTERESIS` to spare. Otherwise it takes the first free spot at the
 * largest size that has one. Null where no spot is free at any size: no
 * loupe, rather than one over a handle.
 */
export function placeLoupe(layout: LoupeLayout, kept: LoupeSpot | null): LoupePlace | null {
  const still = kept && at(layout, kept, GAP);
  if (still) return first(layout, GAP + HYSTERESIS, kept.size) ?? still;
  return first(layout, GAP);
}
