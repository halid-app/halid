import { useRef, useState, type MouseEvent, type ReactNode } from 'react';
import type { Picture } from '../../backend';
import type { Crop, FrameLayout } from '../../backend/contract.gen';
import { acrossSide, handleAt, HANDLES, movedSide, sideOf, type Handle } from '../../domain/corners';
import { LOUPE_ZOOM, loupeRegion, placeLoupe, type LoupePlace, type LoupeSpot, type Rect } from '../../domain/loupe';
import type { Quad } from '../../domain/region';
import { cn } from '../../lib/cn';
import { drag } from '../../lib/drag';
import { SETTLE_MS, useSettled } from '../../lib/settled';
import { Frame } from '../../ui';

/** A corner's handle, in CSS pixels. */
const HANDLE = 10;
/** A side let go this near an edge found, in CSS pixels, goes onto it (FR-GEO-09). */
const SNAP = 6;

/** The frame's outline: white over a dark line, so it shows on any capture. */
function Outline({ quad }: { quad: Quad }) {
  const points = quad.map((p) => p.join(',')).join(' ');
  return (
    <svg viewBox="0 0 1 1" preserveAspectRatio="none" className="pointer-events-none absolute inset-0 size-full">
      <polygon
        points={points}
        fill="none"
        stroke="var(--color-on-photo-outline)"
        strokeWidth={3}
        vectorEffect="non-scaling-stroke"
      />
      <polygon
        points={points}
        fill="none"
        stroke="var(--color-on-photo)"
        strokeWidth={1}
        vectorEffect="non-scaling-stroke"
      />
    </svg>
  );
}

/**
 * The edges detection found on the capture (FR-GEO-09), faint: those of the
 * sides the selected handle moves a little less so.
 */
function FoundEdges({ edges, selected }: { edges: FrameLayout['edges']; selected: Handle }) {
  const k = sideOf(selected);
  const near = k === null ? [(selected / 2 + 3) % 4, selected / 2] : [k];
  return (
    <svg
      data-component="FoundEdges"
      viewBox="0 0 1 1"
      preserveAspectRatio="none"
      className="pointer-events-none absolute inset-0 size-full"
    >
      {edges.flatMap((side, i) =>
        side.map(([a, b], j) => (
          <line
            key={`${i}-${j}`}
            x1={a[0]}
            y1={a[1]}
            x2={b[0]}
            y2={b[1]}
            stroke="var(--color-thirds)"
            strokeOpacity={near.includes(i) ? 0.9 : 0.4}
            strokeWidth={1}
            strokeDasharray="6 4"
            vectorEffect="non-scaling-stroke"
          />
        )),
      )}
    </svg>
  );
}

/** One side's handle, at its middle: round, where a corner's is square; the selected one filled. */
function SideHandle({
  at,
  across,
  selected,
  onDown,
}: {
  at: [number, number];
  /** It moves across the capture (a left or right side), or down it. */
  across: boolean;
  selected: boolean;
  onDown: (e: MouseEvent) => void;
}) {
  return (
    <div
      data-component="SideHandle"
      onMouseDown={onDown}
      className={cn(
        'absolute -translate-1/2 rounded-full border border-on-photo-outline',
        across ? 'cursor-ew-resize' : 'cursor-ns-resize',
        selected ? 'bg-on-photo' : 'bg-on-photo/40',
      )}
      style={{ left: `${at[0] * 100}%`, top: `${at[1] * 100}%`, width: HANDLE, height: HANDLE }}
    />
  );
}

/** One corner's handle: the selected one filled. */
function CornerHandle({
  at,
  selected,
  onDown,
}: {
  at: [number, number];
  selected: boolean;
  onDown: (e: MouseEvent) => void;
}) {
  return (
    <div
      data-component="CornerHandle"
      onMouseDown={onDown}
      className={cn(
        'absolute -translate-1/2 cursor-move border border-on-photo-outline',
        selected ? 'bg-on-photo' : 'bg-on-photo/40',
      )}
      style={{ left: `${at[0] * 100}%`, top: `${at[1] * 100}%`, width: HANDLE, height: HANDLE }}
    />
  );
}

/** 5× round the selected corner, with a crosshair on it, where `placeLoupe` puts it. */
function Loupe({
  at,
  size,
  place,
  children,
}: {
  at: [number, number];
  size: { w: number; h: number };
  place: LoupePlace;
  children: ReactNode;
}) {
  const [w, h] = [size.w * LOUPE_ZOOM, size.h * LOUPE_ZOOM];
  const { x, y, d } = place;
  return (
    <div
      data-component="Loupe"
      className="pointer-events-none absolute z-[2] overflow-hidden rounded-full border border-on-photo outline outline-1 outline-on-photo-outline"
      style={{ left: x, top: y, width: d, height: d }}
    >
      <div className="absolute" style={{ width: w, height: h, left: d / 2 - at[0] * w, top: d / 2 - at[1] * h }}>
        {children}
      </div>
      <div className="absolute inset-y-0 left-1/2 w-px bg-thirds" />
      <div className="absolute inset-x-0 top-1/2 h-px bg-thirds" />
    </div>
  );
}

interface CornersOverlayProps {
  quad: Quad;
  selected: Handle;
  /** The edges detection found, in the capture view. */
  edges: FrameLayout['edges'];
  /** The capture's size in full-resolution pixels: what a side moves square to itself in. */
  capture: readonly number[];
  /** The capture as it's drawn under the overlay, for the loupe. */
  picture: Picture;
  /** Part of the capture from its full resolution, for the loupe: `rect` normalised to it, `px` device pixels. */
  region: (rect: Crop, px: { w: number; h: number }) => Picture;
  size: { w: number; h: number };
  /** Where the loupe may sit: the light table round the capture, in the capture's pixels; none when zoomed. */
  room: Rect | null;
  /** The light table's own controls over it, which the loupe keeps off, in the same pixels. */
  controls: readonly Rect[];
  /** A corner pressed (which selects it), or dragged, with the drag's run: one step to undo. */
  onCorner: (i: number, p: [number, number], run?: symbol) => void;
  /** A side pressed (which selects it), or dragged square to itself: the corners as it leaves them. */
  onSide: (k: number, quad: Quad, run?: symbol) => void;
  /** A handle let go after its drag: onto an edge found within `tolerance` (a share of the capture's width), or, Alt held, where it is (`null`). */
  onDrop: (run: symbol, tolerance: number | null) => void;
}

/**
 * The frame's corners on its capture: the outline, the edges detection
 * found, a handle at each corner and at each side's middle, no warped
 * preview, and a loupe on the selected handle, never over one. Drag a
 * handle to move it: let go near an edge, it goes onto it, unless Alt is
 * held.
 */
export function CornersOverlay({
  quad,
  selected,
  edges,
  capture,
  picture,
  region,
  size,
  room,
  controls,
  onCorner,
  onSide,
  onDrop,
}: CornersOverlayProps) {
  const view = useRef<HTMLDivElement>(null);
  // The loupe's spot, kept from one render to the next so it moves only when it must.
  const [kept, setKept] = useState<LoupeSpot | null>(null);

  const start = (e: MouseEvent, h: Handle) => {
    const el = view.current;
    if (e.button !== 0 || !el) return;
    e.preventDefault();
    // Where the capture is as each move comes: a zoomed view may move to keep the handle in sight.
    const point = (x: number, y: number): [number, number] => {
      const r = el.getBoundingClientRect();
      return [(x - r.left) / r.width, (y - r.top) / r.height];
    };
    const up = (ev: globalThis.MouseEvent, run: symbol) => onDrop(run, ev.altKey ? null : SNAP / size.w);
    const k = sideOf(h);
    if (k === null) {
      onCorner(h / 2, quad[h / 2]);
      return drag((ev, run) => onCorner(h / 2, point(ev.clientX, ev.clientY), run), up);
    }
    // Square to itself, from where it was pressed.
    const [from, before] = [point(e.clientX, e.clientY), quad];
    onSide(k, quad);
    drag((ev, run) => {
      const by = acrossSide(before, k, from, point(ev.clientX, ev.clientY), capture);
      onSide(k, movedSide(before, k, by, capture), run);
    }, up);
  };

  const at = handleAt(quad, selected);
  const handles = Array.from({ length: HANDLES }, (_, h) => {
    const [x, y] = handleAt(quad, h);
    return { x: x * size.w - HANDLE / 2, y: y * size.h - HANDLE / 2, w: HANDLE, h: HANDLE };
  });
  const place = room && placeLoupe({ room, handles, selected, controls }, kept);
  if (place && (place.spot !== kept?.spot || place.size !== kept.size)) setKept({ spot: place.spot, size: place.size });
  // The capture round the corner at its full resolution, once the loupe has settled: over the drawn capture,
  // magnified, which shows meanwhile.
  const sharp = place && loupeRegion(at, size, place.d, window.devicePixelRatio || 1);
  const sharpKey = sharp && `${Object.values(sharp.rect).join(',')}|${sharp.px.w}x${sharp.px.h}`;
  const settled = useSettled(sharpKey, SETTLE_MS) === sharpKey ? sharp : null;
  return (
    <div ref={view} data-component="CornersOverlay" className="absolute inset-0">
      <FoundEdges edges={edges} selected={selected} />
      <Outline quad={quad} />
      {Array.from({ length: HANDLES }, (_, h) => {
        const k = sideOf(h);
        return k === null ? (
          <CornerHandle key={h} at={quad[h / 2]} selected={h === selected} onDown={(e) => start(e, h)} />
        ) : (
          <SideHandle
            key={h}
            at={handleAt(quad, h)}
            across={k % 2 === 1}
            selected={h === selected}
            onDown={(e) => start(e, h)}
          />
        );
      })}
      {place && (
        <Loupe at={at} size={size} place={place}>
          <Frame picture={picture} width={size.w * LOUPE_ZOOM} height={size.h * LOUPE_ZOOM} />
          {settled && (
            <Frame
              key={sharpKey}
              dataRole="loupe-full-res"
              picture={region(settled.rect, settled.px)}
              width={settled.rect.w * size.w * LOUPE_ZOOM}
              height={settled.rect.h * size.h * LOUPE_ZOOM}
              className="absolute bg-transparent"
              style={{
                left: settled.rect.x * size.w * LOUPE_ZOOM,
                top: settled.rect.y * size.h * LOUPE_ZOOM,
                outline: 'none',
              }}
            />
          )}
          <FoundEdges edges={edges} selected={selected} />
          <Outline quad={quad} />
        </Loupe>
      )}
    </div>
  );
}
