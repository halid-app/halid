// A frame's shape as it's drawn: in Edit's light table (FR-VIEW-03), and in
// its place on a strip, which has its format's shape.
import type { Crop } from '../backend/contract.gen';

export interface Size {
  w: number;
  h: number;
}

/** Within 2% of each other's width over height: the same shape, as drawn. */
const sameShape = (a: Size, b: Size) => Math.abs(a.w / a.h / (b.w / b.h) - 1) < 0.02;

/**
 * The output as the picture on show (`drawn`, its pixels) has it. A new
 * shape (a quarter turn) waits for its picture:
 * until then the frame keeps the shape of the one on show, at the same long
 * edge, so it's never stretched into the new one.
 */
export function shownOutput(latest: Size, drawn: readonly [number, number] | null): Size {
  if (!drawn || drawn[0] <= 0 || drawn[1] <= 0) return latest;
  const picture = { w: drawn[0], h: drawn[1] };
  if (sameShape(picture, latest)) return latest;
  const long = Math.max(latest.w, latest.h);
  const shape = picture.w / picture.h;
  return shape >= 1 ? { w: long, h: long / shape } : { w: long * shape, h: long };
}

/**
 * Where a frame's output sits in its place on a strip (`place`, at the
 * format's shape), normalised to the place. At that shape it fills it.
 * Another shape (turned to portrait, cropped square) shows whole, as large
 * as fits, in the middle: a portrait 35mm frame stands as tall as the
 * others, with the film either side.
 */
export function placed(output: Size, place: Size): Crop {
  if (sameShape(output, place)) return { x: 0, y: 0, w: 1, h: 1 };
  const wider = output.w / output.h / (place.w / place.h);
  const [w, h] = [Math.min(1, wider), Math.min(1, 1 / wider)];
  return { x: (1 - w) / 2, y: (1 - h) / 2, w, h };
}
