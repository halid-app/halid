// A frame's shape as it's drawn: in Edit's light table (FR-VIEW-03), and in
// its place on a Review strip, which has its format's shape.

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
 * A frame's output in its place on a strip (`place`, at the format's
 * shape), in whole pixels. At that shape it fills it. Another shape (turned
 * to portrait, cropped square) shows whole, as large as fits: a portrait
 * 35mm frame stands as tall as the others, with the film either side.
 */
export function placed(output: Size, place: Size): Size {
  if (sameShape(output, place)) return place;
  const scale = Math.min(place.w / output.w, place.h / output.h);
  return { w: Math.round(output.w * scale), h: Math.round(output.h * scale) };
}
