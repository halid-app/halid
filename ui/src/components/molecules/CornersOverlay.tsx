import { useRef, type MouseEvent, type ReactNode } from 'react';
import type { Picture } from '../../backend';
import type { Quad } from '../../domain/region';
import { cn } from '../../lib/cn';
import { Frame } from '../atoms';

/** The loupe: 176 px across, at 5×. */
const LOUPE = 176;
const ZOOM = 5;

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
        'absolute size-2.5 -translate-1/2 cursor-move border border-on-photo-outline',
        selected ? 'bg-on-photo' : 'bg-on-photo/40',
      )}
      style={{ left: `${at[0] * 100}%`, top: `${at[1] * 100}%` }}
    />
  );
}

/** 5× round the selected corner, with a crosshair on it. */
function Loupe({
  at,
  size,
  children,
  side,
}: {
  at: [number, number];
  size: { w: number; h: number };
  side: 'left' | 'right';
  children: ReactNode;
}) {
  const [w, h] = [size.w * ZOOM, size.h * ZOOM];
  return (
    <div
      data-component="Loupe"
      className="pointer-events-none absolute top-3 z-[2] overflow-hidden rounded-full border border-on-photo outline outline-1 outline-on-photo-outline"
      style={{ width: LOUPE, height: LOUPE, [side]: 12 }}
    >
      <div
        className="absolute"
        style={{ width: w, height: h, left: LOUPE / 2 - at[0] * w, top: LOUPE / 2 - at[1] * h }}
      >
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
  onCorner: (i: number, p: [number, number]) => void;
}

/**
 * The frame's corners on its capture (the handoff's `CaptureView` with
 * `CornerHandle`s): the outline and the four handles, no warped preview,
 * and a loupe on the selected corner. Drag a handle to move it.
 */
export function CornersOverlay({ quad, selected, picture, size, onCorner }: CornersOverlayProps) {
  const view = useRef<HTMLDivElement>(null);

  const start = (e: MouseEvent, i: number) => {
    const el = view.current;
    if (e.button !== 0 || !el) return;
    e.preventDefault();
    const r = el.getBoundingClientRect();
    const point = (x: number, y: number): [number, number] => [(x - r.left) / r.width, (y - r.top) / r.height];
    onCorner(i, quad[i]);
    const move = (ev: globalThis.MouseEvent) => onCorner(i, point(ev.clientX, ev.clientY));
    const up = () => {
      window.removeEventListener('mousemove', move);
      window.removeEventListener('mouseup', up);
    };
    window.addEventListener('mousemove', move);
    window.addEventListener('mouseup', up);
  };

  const at = quad[selected];
  return (
    <div ref={view} data-component="CornersOverlay" className="absolute inset-0">
      <Outline quad={quad} />
      {quad.map((p, i) => (
        <CornerHandle key={i} at={p} selected={i === selected} onDown={(e) => start(e, i)} />
      ))}
      <Loupe at={at} size={size} side={at[0] < 0.5 ? 'right' : 'left'}>
        <Frame picture={picture} width={size.w * ZOOM} height={size.h * ZOOM} />
        <Outline quad={quad} />
      </Loupe>
    </div>
  );
}
