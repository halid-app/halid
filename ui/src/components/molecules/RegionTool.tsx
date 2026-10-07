import { useRef, type MouseEvent } from 'react';
import type { Crop } from '../../backend/contract.gen';
import { around, moved, spanning } from '../../domain/region';

/** A press that moves less than this is a click: it places the rectangle there. */
const CLICK_PX = 3;

interface RegionToolProps {
  region: Crop;
  onSet: (region: Crop) => void;
}

/**
 * The samplers' rectangle over a view (the handoff's `RegionTool`): drag to
 * draw one, drag inside it to move it, click to put it there. Neutral white
 * with a dark outline: nothing on a photo is orange. It fills the view it
 * sits in, and works in that view's normalised coordinates.
 */
export function RegionTool({ region, onSet }: RegionToolProps) {
  const box = useRef<HTMLDivElement>(null);

  const down = (e: MouseEvent) => {
    const el = box.current;
    if (e.button !== 0 || !el) return;
    e.preventDefault();
    const r = el.getBoundingClientRect();
    const point = (x: number, y: number): [number, number] => [(x - r.left) / r.width, (y - r.top) / r.height];
    const start = point(e.clientX, e.clientY);
    const inside =
      start[0] >= region.x &&
      start[0] <= region.x + region.w &&
      start[1] >= region.y &&
      start[1] <= region.y + region.h;
    const origin = { x: e.clientX, y: e.clientY };
    let dragged = false;
    const move = (ev: globalThis.MouseEvent) => {
      if (!dragged && Math.hypot(ev.clientX - origin.x, ev.clientY - origin.y) < CLICK_PX) return;
      dragged = true;
      const p = point(ev.clientX, ev.clientY);
      onSet(inside ? moved(region, p[0] - start[0], p[1] - start[1]) : spanning(start, p));
    };
    const up = () => {
      window.removeEventListener('mousemove', move);
      window.removeEventListener('mouseup', up);
      if (!dragged && !inside) onSet(around(start, region.w, region.h));
    };
    window.addEventListener('mousemove', move);
    window.addEventListener('mouseup', up);
  };

  return (
    <div ref={box} data-component="RegionTool" onMouseDown={down} className="absolute inset-0 cursor-crosshair">
      <div
        className="absolute cursor-move border border-on-photo bg-region-fill outline outline-1 outline-on-photo-outline"
        style={{
          left: `${region.x * 100}%`,
          top: `${region.y * 100}%`,
          width: `${region.w * 100}%`,
          height: `${region.h * 100}%`,
        }}
      />
    </div>
  );
}
