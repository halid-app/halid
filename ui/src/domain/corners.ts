// The frame's corners mode (SPEC §10.2, FR-GEO-01, -10): the handles the
// keys and the mouse move, round the frame from its top left, and a side
// moved square to itself. A draft the hand moves, in the capture view's
// normalised coordinates; what it may be is the backend's (`fit_corners`).
import type { CornersHold } from '../backend/contract.gen';
import type { Quad } from './region';

/**
 * A handle, round the frame from its top left: the corners TL, TR, BR, BL
 * at 0, 2, 4 and 6, and the side after each (top, right, bottom, left) at 1,
 * 3, 5 and 7.
 */
export type Handle = number;

export const HANDLES = 8;

const CORNER_NAMES = ['top left', 'top right', 'bottom right', 'bottom left'];
const SIDE_NAMES = ['top', 'right', 'bottom', 'left'];

/** A side's handle (`k` its side, 0–3), or `null` for a corner's. */
export const sideOf = (h: Handle): number | null => (h % 2 === 1 ? (h - 1) / 2 : null);

/** What the backend's fit holds on to for a handle. */
export const holdOf = (h: Handle): CornersHold =>
  h % 2 === 1 ? { type: 'side', side: (h - 1) / 2 } : { type: 'corner', corner: h / 2 };

/** A handle as the mode bar names it. */
export const handleName = (h: Handle): string =>
  h % 2 === 1 ? `${SIDE_NAMES[(h - 1) / 2]} side` : `${CORNER_NAMES[h / 2]} corner`;

/** Where a handle sits: its corner, or its side's middle. */
export function handleAt(q: Quad, h: Handle): [number, number] {
  const k = sideOf(h);
  if (k === null) return q[h / 2];
  const [a, b] = [q[k], q[(k + 1) % 4]];
  return [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
}

/** Side `k`'s unit normal in pixels of a capture of `size`: down for the top and bottom, right for the sides. */
function normal(q: Quad, k: number, [w, h]: readonly number[]): [number, number] {
  const [a, b] = [q[k], q[(k + 1) % 4]];
  const [dx, dy] = [(b[0] - a[0]) * w, (b[1] - a[1]) * h];
  const len = Math.hypot(dx, dy) || 1;
  const n: [number, number] = [-dy / len, dx / len];
  const flip = k % 2 === 0 ? n[1] < 0 : n[0] < 0;
  return flip ? [-n[0], -n[1]] : n;
}

/** Side `k` moved square to itself by `by` pixels of a capture of `size`: down or right for more. */
export function movedSide(q: Quad, k: number, by: number, size: readonly number[]): Quad {
  const [nx, ny] = normal(q, k, size);
  const shift = (p: [number, number]): [number, number] => [p[0] + (nx * by) / size[0], p[1] + (ny * by) / size[1]];
  return q.map((p, i) => (i === k || i === (k + 1) % 4 ? shift(p) : p)) as Quad;
}

/** How far the hand moved from `from` to `to` square to side `k`, in pixels of a capture of `size`. */
export function acrossSide(q: Quad, k: number, from: [number, number], to: [number, number], size: readonly number[]) {
  const [nx, ny] = normal(q, k, size);
  return (to[0] - from[0]) * size[0] * nx + (to[1] - from[1]) * size[1] * ny;
}
