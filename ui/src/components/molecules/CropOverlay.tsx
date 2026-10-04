import { useRef, useState, type MouseEvent } from 'react';
import type { Crop, CropHold } from '../../backend/contract.gen';
import { anchorOf, aspectOf, edgeHold, fromCorner, MOVED, pushEdge, type Corner } from '../../domain/crop';
import type { Edge } from '../../domain/region';

const CORNERS: Corner[] = ['tl', 'tr', 'br', 'bl'];
const EDGES: Edge[] = ['up', 'right', 'down', 'left'];

/** Where a handle sits on the box, as fractions of it. */
const HANDLE_AT: Record<Corner | Edge, [number, number]> = {
  tl: [0, 0],
  tr: [1, 0],
  br: [1, 1],
  bl: [0, 1],
  up: [0.5, 0],
  right: [1, 0.5],
  down: [0.5, 1],
  left: [0, 0.5],
};

const CURSOR: Record<Corner | Edge, string> = {
  tl: 'nwse-resize',
  br: 'nwse-resize',
  tr: 'nesw-resize',
  bl: 'nesw-resize',
  up: 'ns-resize',
  down: 'ns-resize',
  left: 'ew-resize',
  right: 'ew-resize',
};

/** A handle on the box: a square at a corner, a bar at an edge. Neutral, never orange. */
function CropHandle({ at, onDown }: { at: Corner | Edge; onDown: (e: MouseEvent, at: Corner | Edge) => void }) {
  const [x, y] = HANDLE_AT[at];
  const bar =
    at === 'up' || at === 'down' ? 'h-[5px] w-3.5' : at === 'left' || at === 'right' ? 'h-3.5 w-[5px]' : 'size-2';
  return (
    <div
      data-component="CropHandle"
      onMouseDown={(e) => onDown(e, at)}
      className={`absolute -translate-1/2 border border-on-photo-outline bg-on-photo ${bar}`}
      style={{ left: `${x * 100}%`, top: `${y * 100}%`, cursor: CURSOR[at] }}
    />
  );
}

interface CropOverlayProps {
  /** The box, normalised in the frame view. */
  draft: Crop;
  /** The frame view's size in pixels: the box keeps its shape in them. */
  size: readonly [number, number];
  /** A box where the hand put it, and what the hand held on to. */
  onSet: (crop: Crop, hold: CropHold) => void;
}

/**
 * Crop mode over the frame view (the handoff's `CropOverlay`, `CropBox`,
 * `CropHandle`): the box, dimming what's outside it, with handles at its
 * corners and edges and a thirds grid while it's dragged. It fills the
 * view it sits in, which must clip it.
 */
export function CropOverlay({ draft, size, onSet }: CropOverlayProps) {
  const view = useRef<HTMLDivElement>(null);
  const [dragging, setDragging] = useState(false);

  const start = (e: MouseEvent, what: 'move' | Corner | Edge) => {
    const el = view.current;
    if (e.button !== 0 || !el) return;
    e.preventDefault();
    e.stopPropagation();
    const r = el.getBoundingClientRect();
    const point = (x: number, y: number): [number, number] => [(x - r.left) / r.width, (y - r.top) / r.height];
    const from = point(e.clientX, e.clientY);
    const box = draft;
    const aspect = aspectOf(box, size);
    setDragging(true);
    const move = (ev: globalThis.MouseEvent) => {
      const p = point(ev.clientX, ev.clientY);
      const [dx, dy] = [p[0] - from[0], p[1] - from[1]];
      if (what === 'move') onSet({ ...box, x: box.x + dx, y: box.y + dy }, MOVED);
      else if (what === 'up' || what === 'down')
        onSet(pushEdge(box, what, what === 'up' ? -dy : dy, size), edgeHold(box, what));
      else if (what === 'left' || what === 'right')
        onSet(pushEdge(box, what, what === 'left' ? -dx : dx, size), edgeHold(box, what));
      else onSet(fromCorner(anchorOf(box, what), p, aspect, size), { type: 'point', at: anchorOf(box, what) });
    };
    const up = () => {
      setDragging(false);
      window.removeEventListener('mousemove', move);
      window.removeEventListener('mouseup', up);
    };
    window.addEventListener('mousemove', move);
    window.addEventListener('mouseup', up);
  };

  return (
    <div ref={view} data-component="CropOverlay" className="absolute inset-0">
      <div
        data-component="CropBox"
        onMouseDown={(e) => start(e, 'move')}
        className="absolute cursor-move border border-on-photo outline outline-1 outline-on-photo-outline"
        style={{
          left: `${draft.x * 100}%`,
          top: `${draft.y * 100}%`,
          width: `${draft.w * 100}%`,
          height: `${draft.h * 100}%`,
          boxShadow: '0 0 0 9999px var(--color-crop-dim)',
        }}
      >
        {dragging &&
          [1, 2].map((i) => (
            <div key={i}>
              <div className="absolute inset-y-0 w-px bg-thirds" style={{ left: `${(i * 100) / 3}%` }} />
              <div className="absolute inset-x-0 h-px bg-thirds" style={{ top: `${(i * 100) / 3}%` }} />
            </div>
          ))}
        {[...CORNERS, ...EDGES].map((at) => (
          <CropHandle key={at} at={at} onDown={start} />
        ))}
      </div>
    </div>
  );
}
