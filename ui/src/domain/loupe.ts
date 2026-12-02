// Where the corners' loupe sits (§10.2), in CSS pixels in the capture's space as the light table draws it.
import type { Crop } from '../backend/contract.gen';
import tokens from '../styles/design-tokens.json';
import type { Size } from './shape';

/** A rectangle in CSS pixels. */
export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export const LOUPE_ZOOM = 5;

/** What a window `win` round `at` shows of the capture drawn `size`, normalised, and the device pixels it covers. */
export function inSight(at: readonly [number, number], size: Size, win: Size, dpr: number): { rect: Crop; px: Size } {
  const span = (c: number, across: number, seen: number) => [
    Math.max(0, c - seen / 2 / across),
    Math.min(1, c + seen / 2 / across),
  ];
  const [[x0, x1], [y0, y1]] = [span(at[0], size.w, win.w), span(at[1], size.h, win.h)];
  const rect = { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
  return {
    rect,
    px: {
      w: Math.max(1, Math.round(rect.w * size.w * dpr)),
      h: Math.max(1, Math.round(rect.h * size.h * dpr)),
    },
  };
}

/** Its diameters, largest first: the design's, and smaller only where no spot is free at a larger one. */
const SIZES = [1, 0.75, 0.5].map((f) => Math.round(tokens.size.loupe * f));

/** Fractions of the way across and down the room, in the order tried: corners (top right first), edges, centre. */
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

const MARGIN = 12;
/** The least room between its ring and anything it keeps off. */
const GAP = 8;
/** More than `GAP` a larger size needs to grow back, so a handle dragged along the line doesn't make it flicker. */
const HYSTERESIS = 16;

export interface LoupeLayout {
  /** Where it may sit: the whole light table. */
  room: Rect;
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

/** It keeps a free spot, so it never moves while nothing is under it; null rather than over a handle. */
export function placeLoupe(layout: LoupeLayout, kept: LoupeSpot | null): LoupePlace | null {
  const still = kept && at(layout, kept, GAP);
  if (still) return first(layout, GAP + HYSTERESIS, kept.size) ?? still;
  return first(layout, GAP);
}
