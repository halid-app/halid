// Edit's zoom (FR-VIEW-03): fit, or 25–400% of the frame's full
// resolution, with the view's centre kept on the frame. A zoom counts
// screen pixels per output pixel, so 100% shows the frame's full
// resolution pixel for pixel; a scale counts CSS pixels per output pixel,
// as the light table lays the frame out (`dpr` screen pixels per CSS pixel).
import type { Crop } from '../backend/contract.gen';

/** The zoom steps, 25% to 400%. */
export const ZOOMS = [0.25, 0.5, 1, 2, 4] as const;

export type Zoom = 'fit' | number;

export interface Size {
  w: number;
  h: number;
}

/** Room round the photo when it fits: 24px each side, 14px above and below. */
const FIT_PAD: Size = { w: 48, h: 28 };

/** The room a fitted photo has in the light table. */
export const roomOf = (table: Size): Size => ({
  w: Math.max(100, table.w - FIT_PAD.w),
  h: Math.max(100, table.h - FIT_PAD.h),
});

/** The scale at which the output fits the room. */
const fitScale = (output: Size, room: Size) => Math.min(room.w / output.w, room.h / output.h);

/** The next step in or out from a zoom; out past the fit's zoom is fit again. */
export function stepZoom(zoom: Zoom, fit: number, inwards: boolean): Zoom {
  const now = zoom === 'fit' ? fit : zoom;
  if (inwards) return ZOOMS.find((z) => z > now * 1.01) ?? ZOOMS[ZOOMS.length - 1];
  const next = [...ZOOMS].reverse().find((z) => z < now * 0.99);
  return next === undefined || next <= fit ? 'fit' : next;
}

/**
 * The output as the picture on show (`drawn`, its pixels) has it. A new
 * shape (a quarter turn, the crop's orientation) waits for its picture:
 * until then the frame keeps the shape of the one on show, at the same long
 * edge, so it's never stretched into the new one.
 */
export function shownOutput(latest: Size, drawn: readonly [number, number] | null): Size {
  if (!drawn || drawn[0] <= 0 || drawn[1] <= 0) return latest;
  const shape = drawn[0] / drawn[1];
  if (Math.abs(shape / (latest.w / latest.h) - 1) < 0.02) return latest;
  const long = Math.max(latest.w, latest.h);
  return shape >= 1 ? { w: long, h: long / shape } : { w: long * shape, h: long };
}

/** The largest zoom. */
export const MAX_ZOOM = ZOOMS[ZOOMS.length - 1];

/** A pinch's zoom: `factor` times the view's, up to 400%; down to its fit, which is fit. */
export function pinched(view: Pick<ZoomView, 'zoom' | 'fit'>, factor: number): Zoom {
  const zoom = Math.min(MAX_ZOOM, view.zoom * factor);
  return zoom <= view.fit * 1.001 ? 'fit' : zoom;
}

/** A double click's zoom: fit goes to 100% (the next step, when fit is that close already); a zoom, back to fit. */
export function doubleClicked(zoom: Zoom, fit: number): Zoom {
  if (zoom !== 'fit') return 'fit';
  return fit < 0.99 ? 1 : stepZoom('fit', fit, true);
}

/**
 * The centre that keeps the frame's point under `point` (in the light
 * table's CSS pixels) under it, going from `now` to `next`, the same frame
 * at another zoom.
 */
export function centreKeeping(
  now: Pick<ZoomView, 'left' | 'top' | 'w' | 'h'>,
  next: Pick<ZoomView, 'w' | 'h'>,
  point: readonly [number, number],
  table: Size,
): [number, number] {
  const on = [(point[0] - now.left) / now.w, (point[1] - now.top) / now.h];
  return [on[0] + (table.w / 2 - point[0]) / next.w, on[1] + (table.h / 2 - point[1]) / next.h];
}

/** The light table at a zoom: where the frame's output sits in it, and what it shows. */
export interface ZoomView {
  /** CSS pixels per output pixel. */
  scale: number;
  /** Screen pixels per output pixel: the zoom, or the fit's. */
  zoom: number;
  /** The fit's zoom, for stepping out of it. */
  fit: number;
  /** The output at this scale, and where its top left sits in the table. */
  w: number;
  h: number;
  left: number;
  top: number;
  /** The view's centre, kept on the frame: in the middle along a side that fits. */
  centre: [number, number];
  /** Larger than the table, across or down: it pans, and the navigator shows. */
  overflows: boolean;
  /** The part of the output the table shows, normalised to it. */
  visible: Crop;
}

export function zoomView(zoom: Zoom, centre: [number, number], output: Size, table: Size, dpr = 1): ZoomView {
  const fit = fitScale(output, roomOf(table));
  const scale = zoom === 'fit' ? fit : zoom / dpr;
  const [w, h] = [output.w * scale, output.h * scale];
  const along = (c: number, size: number, space: number) => {
    const half = space / size / 2;
    return half >= 0.5 ? 0.5 : Math.max(half, Math.min(1 - half, c));
  };
  const kept: [number, number] = [along(centre[0], w, table.w), along(centre[1], h, table.h)];
  const shown = { w: Math.min(1, table.w / w), h: Math.min(1, table.h / h) };
  return {
    scale,
    zoom: scale * dpr,
    fit: fit * dpr,
    w,
    h,
    left: table.w / 2 - kept[0] * w,
    top: table.h / 2 - kept[1] * h,
    centre: kept,
    overflows: w > table.w + 0.5 || h > table.h + 0.5,
    visible: { x: kept[0] - shown.w / 2, y: kept[1] - shown.h / 2, ...shown },
  };
}

/**
 * How many of the detail preview's pixels a screen pixel needs before it
 * looks sharp: the preview is binned from the RAW (2×2), resampled at that
 * size and a JPEG, so shown near one to one it is soft.
 */
const PREVIEW_OVERSAMPLE = 2;

/**
 * The scale to render full-resolution tiles at, in output pixels per
 * full-resolution pixel: none while the detail preview (`detail` of its
 * pixels per output pixel) has twice as many pixels as the screen shows.
 */
export const tileScale = (zoom: number, detail: number): number | null =>
  zoom * PREVIEW_OVERSAMPLE > detail ? Math.min(1, zoom) : null;

/** Full-resolution renders come in tiles this many pixels square. */
const TILE = 512;

/**
 * The tiles a view needs at a tile scale: those it shows and half a tile
 * round them, top row first, so the view fills in from the top. A tile
 * stays the same while the view pans, so only the new ones are rendered.
 */
export function tiles(visible: Crop, output: Size, scale: number): Crop[] {
  const tw = TILE / (output.w * scale);
  const th = TILE / (output.h * scale);
  const range = (from: number, size: number, step: number) => {
    const first = Math.max(0, Math.floor((from - step / 2) / step));
    const last = Math.min(Math.ceil(1 / step - 1e-9) - 1, Math.floor((from + size + step / 2) / step));
    return Array.from({ length: Math.max(0, last - first + 1) }, (_, i) => first + i);
  };
  return range(visible.y, visible.h, th).flatMap((j) =>
    range(visible.x, visible.w, tw).map((i) => ({
      x: i * tw,
      y: j * th,
      w: Math.min(tw, 1 - i * tw),
      h: Math.min(th, 1 - j * th),
    })),
  );
}

/** The zoom readout: "FIT · 17%", "100%". */
export const zoomText = (zoom: Zoom, view: Pick<ZoomView, 'zoom'>) =>
  `${zoom === 'fit' ? 'FIT · ' : ''}${Math.round(view.zoom * 100)}%`;
