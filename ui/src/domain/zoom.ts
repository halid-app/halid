// Edit's zoom (FR-VIEW-03): a zoom counts screen pixels per output pixel, a scale CSS pixels.
import type { Crop } from '../backend/contract.gen';
import { deviceSpan, type PixelBox, type Size } from './shape';

const ZOOMS = [0.25, 0.5, 1, 2, 4] as const;

export type Zoom = 'fit' | number;

const FIT_PAD: Size = { w: 48, h: 28 };
/** Under the frame at fit: room for the zoom control, 12 px up and 28 px tall, and a gap (ZoomedFrame). */
const UNDER_FIT = 44;

export const roomOf = (table: Size): Size => ({
  w: Math.max(100, table.w - FIT_PAD.w),
  h: Math.max(100, table.h - FIT_PAD.h),
});

const fitScale = (output: Size, room: Size) => Math.min(room.w / output.w, room.h / output.h);

/** The next step in or out from a zoom; out past the fit's zoom is fit again. */
export function stepZoom(zoom: Zoom, fit: number, inwards: boolean): Zoom {
  const now = zoom === 'fit' ? fit : zoom;
  if (inwards) return ZOOMS.find((z) => z > now * 1.01) ?? ZOOMS[ZOOMS.length - 1];
  const next = [...ZOOMS].reverse().find((z) => z < now * 0.99);
  return next === undefined || next <= fit ? 'fit' : next;
}

const MAX_ZOOM = ZOOMS[ZOOMS.length - 1];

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

/** The centre that keeps the frame's point under `point` (the table's CSS pixels) there at the `next` zoom. */
export function centreKeeping(
  now: Pick<ZoomView, 'left' | 'top' | 'w' | 'h'>,
  next: Pick<ZoomView, 'w' | 'h'>,
  point: readonly [number, number],
  table: Size,
): [number, number] {
  const on = [(point[0] - now.left) / now.w, (point[1] - now.top) / now.h];
  return [on[0] + (table.w / 2 - point[0]) / next.w, on[1] + (table.h / 2 - point[1]) / next.h];
}

export interface ZoomView {
  /** CSS pixels per output pixel. */
  scale: number;
  /** Screen pixels per output pixel: the zoom, or the fit's. */
  zoom: number;
  fit: number;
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
  const fit = fitScale(output, { w: roomOf(table).w, h: Math.max(100, table.h - FIT_PAD.h / 2 - UNDER_FIT) });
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
    // In the middle unless that would put it under the zoom control; then as high as its margin lets it.
    top: h > table.h ? table.h / 2 - kept[1] * h : Math.max(0, Math.min((table.h - h) / 2, table.h - UNDER_FIT - h)),
    centre: kept,
    overflows: w > table.w + 0.5 || h > table.h + 0.5,
    visible: { x: kept[0] - shown.w / 2, y: kept[1] - shown.h / 2, ...shown },
  };
}

/** On whole device pixels, so a picture of the frame's pixels shows one to one. */
export const frameBox = (view: Pick<ZoomView, 'left' | 'top' | 'w' | 'h'>, dpr: number): PixelBox => ({
  x: deviceSpan(view.left, view.left + view.w, dpr),
  y: deviceSpan(view.top, view.top + view.h, dpr),
});

/** Preview pixels per screen pixel to look sharp: the preview is binned 2×2 and resampled, so soft near one to one. */
const PREVIEW_OVERSAMPLE = 2;

/** Output pixels per full-resolution pixel; none while the preview (`detail` per output pixel) is sharp enough. */
export const tileScale = (zoom: number, detail: number): number | null =>
  zoom * PREVIEW_OVERSAMPLE > detail ? Math.min(1, zoom) : null;

const TILE = 512;

/** Those shown and half a tile round, top row first; a tile stays put as the view pans, so only new ones render. */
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
