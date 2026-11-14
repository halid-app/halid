import { useRef, useState, type MouseEvent, type ReactNode } from 'react';
import type { Picture } from '../../backend';
import { LOUPE_ZOOM, placeLoupe, type LoupePlace, type LoupeSpot, type Rect } from '../../domain/loupe';
import type { Quad } from '../../domain/region';
import { cn } from '../../lib/cn';
import { drag } from '../../lib/drag';
import { Frame } from '../../ui';

/** A corner's handle, in CSS pixels. */
const HANDLE = 10;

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
  selected: number;
  /** The capture as it's drawn under the overlay, for the loupe. */
  picture: Picture;
  size: { w: number; h: number };
  /** Where the loupe may sit: the light table round the capture, in the capture's pixels. */
  room: Rect;
  /** The light table's own controls over it, which the loupe keeps off, in the same pixels. */
  controls: readonly Rect[];
  /** A corner pressed (which selects it), or dragged, with the drag's run: one step to undo. */
  onCorner: (i: number, p: [number, number], run?: symbol) => void;
}

/**
 * The frame's corners on its capture: the outline and the four handles, no
 * warped preview, and a loupe on the selected corner, never over a handle.
 * Drag a handle to move it.
 */
export function CornersOverlay({ quad, selected, picture, size, room, controls, onCorner }: CornersOverlayProps) {
  const view = useRef<HTMLDivElement>(null);
  // The loupe's spot, kept from one render to the next so it moves only when it must.
  const [kept, setKept] = useState<LoupeSpot | null>(null);

  const start = (e: MouseEvent, i: number) => {
    const el = view.current;
    if (e.button !== 0 || !el) return;
    e.preventDefault();
    const r = el.getBoundingClientRect();
    const point = (x: number, y: number): [number, number] => [(x - r.left) / r.width, (y - r.top) / r.height];
    onCorner(i, quad[i]);
    drag((ev, run) => onCorner(i, point(ev.clientX, ev.clientY), run));
  };

  const at = quad[selected];
  const handles = quad.map(([x, y]) => ({
    x: x * size.w - HANDLE / 2,
    y: y * size.h - HANDLE / 2,
    w: HANDLE,
    h: HANDLE,
  }));
  const place = placeLoupe({ room, handles, selected, controls }, kept);
  if (place && (place.spot !== kept?.spot || place.size !== kept.size)) setKept({ spot: place.spot, size: place.size });
  return (
    <div ref={view} data-component="CornersOverlay" className="absolute inset-0">
      <Outline quad={quad} />
      {quad.map((p, i) => (
        <CornerHandle key={i} at={p} selected={i === selected} onDown={(e) => start(e, i)} />
      ))}
      {place && (
        <Loupe at={at} size={size} place={place}>
          <Frame picture={picture} width={size.w * LOUPE_ZOOM} height={size.h * LOUPE_ZOOM} />
          <Outline quad={quad} />
        </Loupe>
      )}
    </div>
  );
}
