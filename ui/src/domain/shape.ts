// A frame's shape as drawn: in Edit's light table (FR-VIEW-03), and on a strip at its format's shape.
import type { Crop } from '../backend/contract.gen';
import { cn } from '../lib/cn';

/** A camera's preview as the scan's frames come out: flipped back (FR-GEO-03), turned when upside down (FR-GEO-12). */
export const likeOutput = (scan: { mirrored?: boolean; upsideDown?: boolean }) =>
  cn(scan.mirrored && '-scale-x-100', scan.upsideDown && 'rotate-180');

export interface Size {
  w: number;
  h: number;
}

/** Within 2% of each other's width over height: the same shape, as drawn. */
export const sameShape = (a: Size, b: Size) => Math.abs(a.w / a.h / (b.w / b.h) - 1) < 0.02;

/** A new shape (a quarter turn) waits for its picture: till then it keeps the drawn one's, so it's never stretched. */
export function shownOutput(latest: Size, drawn: readonly [number, number] | null): Size {
  if (!drawn || drawn[0] <= 0 || drawn[1] <= 0) return latest;
  const picture = { w: drawn[0], h: drawn[1] };
  if (sameShape(picture, latest)) return latest;
  const long = Math.max(latest.w, latest.h);
  const shape = picture.w / picture.h;
  return shape >= 1 ? { w: long, h: long / shape } : { w: long * shape, h: long };
}

/** Normalised to the place; another shape shows whole in the middle: a portrait 35mm frame as tall as the others. */
export function placed(output: Size, place: Size): Crop {
  if (sameShape(output, place)) return { x: 0, y: 0, w: 1, h: 1 };
  const wider = output.w / output.h / (place.w / place.h);
  const [w, h] = [Math.min(1, wider), Math.min(1, 1 / wider)];
  return { x: (1 - w) / 2, y: (1 - h) / 2, w, h };
}

/** Ends on whole device pixels, so a picture of exactly `px` pixels shows one to one, never resampled (§9.4). */
export interface Span {
  at: number;
  size: number;
  px: number;
}

export function deviceSpan(a: number, b: number, dpr: number): Span {
  const [from, to] = [Math.round(a * dpr), Math.round(b * dpr)];
  return { at: from / dpr, size: (to - from) / dpr, px: to - from };
}

/** A box on whole device pixels. */
export interface PixelBox {
  x: Span;
  y: Span;
}

export const boxPixels = (box: PixelBox): Size => ({ w: box.x.px, h: box.y.px });

/** A frame's picture in its place on a strip (`placed`), `place` CSS pixels, on whole device pixels. */
export function pictureBox(output: Size, place: Size, dpr: number): PixelBox {
  const p = placed(output, place);
  return {
    x: deviceSpan(p.x * place.w, (p.x + p.w) * place.w, dpr),
    y: deviceSpan(p.y * place.h, (p.y + p.h) * place.h, dpr),
  };
}
