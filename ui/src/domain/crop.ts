// Crop mode's box as the user moves it (SPEC §10.2): its edges and corners
// dragged, keeping its shape in pixels. What the frame keeps of it (the
// format's aspect, inside the picture) is the backend's `fit_crop`; these
// only say where the hand put it, and what it held on to. Boxes are
// normalised in the frame view, whose size in pixels is `size`.
import type { Crop, CropHold } from '../backend/contract.gen';
import type { Edge } from './region';

export type Corner = 'tl' | 'tr' | 'br' | 'bl';

const MIN = 0.02;

/** Width over height in pixels. */
export const aspectOf = (c: Crop, size: readonly [number, number]) => (c.w * size[0]) / (c.h * size[1]);

/** One edge pushed out (`by` > 0) or pulled in; the other side follows about the middle. */
export function pushEdge(c: Crop, edge: Edge, by: number, size: readonly [number, number]): Crop {
  const aspect = aspectOf(c, size);
  switch (edge) {
    case 'right':
    case 'left': {
      const w = Math.max(MIN, c.w + by);
      const h = (w * size[0]) / (aspect * size[1]);
      return { x: edge === 'left' ? c.x + c.w - w : c.x, y: c.y + (c.h - h) / 2, w, h };
    }
    case 'down':
    case 'up': {
      const h = Math.max(MIN, c.h + by);
      const w = (h * size[1] * aspect) / size[0];
      return { x: c.x + (c.w - w) / 2, y: edge === 'up' ? c.y + c.h - h : c.y, w, h };
    }
  }
}

/** A moved box keeps its size: at the picture's edge it stops and slides. */
export const MOVED: CropHold = { type: 'size' };

/** The picture changed under the box (straightened, turned): it shrinks about its centre as little as it takes. */
export const REFITTED: CropHold = { type: 'centre' };

/** An edge pushed or pulled holds the opposite side on its line: the box grows from it, sliding along it if it must. */
export function edgeHold(c: Crop, edge: Edge): CropHold {
  const opposite: Record<Edge, CropHold> = {
    right: { type: 'side', side: 'left', at: c.x },
    left: { type: 'side', side: 'right', at: c.x + c.w },
    down: { type: 'side', side: 'top', at: c.y },
    up: { type: 'side', side: 'bottom', at: c.y + c.h },
  };
  return opposite[edge];
}

/** The corner opposite this one: where a corner's drag holds the box. */
export const anchorOf = (c: Crop, corner: Corner): [number, number] => [
  corner === 'tl' || corner === 'bl' ? c.x + c.w : c.x,
  corner === 'tl' || corner === 'tr' ? c.y + c.h : c.y,
];

/** A box from a corner held still to the pointer, at this aspect in pixels. */
export function fromCorner(
  anchor: [number, number],
  p: [number, number],
  aspect: number,
  size: readonly [number, number],
): Crop {
  const [dx, dy] = [p[0] - anchor[0], p[1] - anchor[1]];
  const wPx = Math.max(Math.abs(dx) * size[0], Math.abs(dy) * size[1] * aspect, MIN * size[0]);
  const [w, h] = [wPx / size[0], wPx / aspect / size[1]];
  return { x: dx < 0 ? anchor[0] - w : anchor[0], y: dy < 0 ? anchor[1] - h : anchor[1], w, h };
}

/** Ratios a crop is named by. */
const RATIOS: [number, string][] = [
  [1, '1:1'],
  [5 / 4, '5:4'],
  [4 / 3, '4:3'],
  [3 / 2, '3:2'],
  [16 / 9, '16:9'],
  [65 / 24, '65:24'],
];

/** A box's shape in words: "3:2 landscape". */
export function shapeText(c: Crop, size: readonly [number, number]): string {
  const a = aspectOf(c, size);
  const long = Math.max(a, 1 / a);
  const named = RATIOS.find(([r]) => Math.abs(r - long) < 0.03)?.[1] ?? `${long.toFixed(2)}:1`;
  return a === 1 ? named : `${named} ${a > 1 ? 'landscape' : 'portrait'}`;
}

/** `CropReadout`: "3712 × 2475 px · 3:2 landscape · −0.4°". */
export function cropReadout(c: Crop, size: readonly [number, number], straighten: number): string {
  const angle =
    Math.abs(straighten) < 0.05 ? '±0.0' : `${straighten > 0 ? '+' : '−'}${Math.abs(straighten).toFixed(1)}`;
  return `${Math.round(c.w * size[0])} × ${Math.round(c.h * size[1])} px · ${shapeText(c, size)} · ${angle}°`;
}
