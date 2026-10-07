import { describe, expect, it } from 'vitest';
import {
  centreKeeping,
  doubleClicked,
  pinched,
  roomOf,
  shownOutput,
  stepZoom,
  tiles,
  tileScale,
  zoomText,
  zoomView,
} from './zoom';

const output = { w: 6000, h: 4000 };
const table = { w: 1060, h: 824 };

describe('zoomView', () => {
  it('fits the output in the room, in the middle of the table', () => {
    const v = zoomView('fit', [0.1, 0.9], output, table);
    const room = roomOf(table);
    expect(v.scale).toBeCloseTo(room.w / output.w);
    expect(v.left).toBeCloseTo((table.w - v.w) / 2);
    expect(v.top).toBeCloseTo((table.h - v.h) / 2);
    expect(v.centre).toEqual([0.5, 0.5]);
    expect(v.overflows).toBe(false);
    expect(v.visible).toEqual({ x: 0, y: 0, w: 1, h: 1 });
    expect(zoomText('fit', v)).toBe('FIT · 17%');
  });

  it('shows the full resolution pixel for pixel at 100%, on any screen', () => {
    const v = zoomView(1, [0.5, 0.5], output, table, 2);
    expect(v.scale).toBe(0.5);
    expect(v.zoom).toBe(1);
    expect(v.w).toBe(3000);
    expect(v.overflows).toBe(true);
    expect(zoomText(1, v)).toBe('100%');
    // Half the table's CSS pixels each way of the centre, in output pixels.
    expect(v.visible.w).toBeCloseTo(table.w / 3000);
  });

  it('keeps the view on the frame, and in the middle along a side that fits', () => {
    const corner = zoomView(1, [0, 1], output, table);
    expect(corner.left).toBeCloseTo(0);
    expect(corner.top).toBeCloseTo(table.h - output.h);
    expect(corner.visible.x).toBeCloseTo(0);
    expect(corner.visible.y + corner.visible.h).toBeCloseTo(1);
    // 25% of a 6000 × 4000 frame: 1500 × 1000, wider than the table but not taller.
    const wide = zoomView(0.25, [0.9, 0.1], output, { w: 1060, h: 1200 });
    expect(wide.centre[1]).toBe(0.5);
    expect(wide.centre[0]).toBeCloseTo(1 - 1060 / 1500 / 2);
  });
});

describe('stepZoom', () => {
  it('steps through 25–400%, and out past the fit is fit', () => {
    expect(stepZoom('fit', 0.17, true)).toBe(0.25);
    expect(stepZoom(0.25, 0.17, true)).toBe(0.5);
    expect(stepZoom(4, 0.17, true)).toBe(4);
    expect(stepZoom(1, 0.17, false)).toBe(0.5);
    expect(stepZoom(0.25, 0.17, false)).toBe('fit');
    // A frame that fits at 60%: 50% would be smaller than fit.
    expect(stepZoom(1, 0.6, false)).toBe('fit');
    expect(stepZoom('fit', 0.6, true)).toBe(1);
  });
});

describe('the shape on show', () => {
  it('is the latest output’s, unless the picture on show has another: then that one’s, at the same long edge', () => {
    expect(shownOutput({ w: 6000, h: 4000 }, [1512, 1008])).toEqual({ w: 6000, h: 4000 });
    expect(shownOutput({ w: 6000, h: 4000 }, null)).toEqual({ w: 6000, h: 4000 });
    // Turned to portrait, the landscape picture still on show: its shape, not stretched.
    expect(shownOutput({ w: 4000, h: 6000 }, [1512, 1008])).toEqual({ w: 6000, h: 4000 });
    expect(shownOutput({ w: 6000, h: 4000 }, [1008, 1512])).toEqual({ w: 4000, h: 6000 });
  });
});

describe('pointer zoom', () => {
  it('a pinch zooms by its factor, up to 400% and down to fit', () => {
    expect(pinched({ zoom: 0.5, fit: 0.3 }, 1.5)).toBeCloseTo(0.75);
    expect(pinched({ zoom: 3, fit: 0.3 }, 2)).toBe(4);
    expect(pinched({ zoom: 0.4, fit: 0.3 }, 0.5)).toBe('fit');
  });

  it('a double click goes from fit to 100%, or the next step when fit is that close, and back', () => {
    expect(doubleClicked('fit', 0.46)).toBe(1);
    expect(doubleClicked('fit', 1.2)).toBe(2);
    expect(doubleClicked(0.75, 0.46)).toBe('fit');
  });

  it('keeps the frame’s point under the pointer where it was', () => {
    const now = zoomView('fit', [0.5, 0.5], output, table);
    const point: [number, number] = [now.left + now.w * 0.8, now.top + now.h * 0.3];
    const centre = centreKeeping(now, zoomView(1, [0.5, 0.5], output, table), point, table);
    const next = zoomView(1, centre, output, table);
    // The same frame point, (0.8, 0.3), under the pointer at 100%.
    expect((point[0] - next.left) / next.w).toBeCloseTo(0.8, 6);
    expect((point[1] - next.top) / next.h).toBeCloseTo(0.3, 6);
  });
});

describe('tiles', () => {
  it('unless the detail has twice the pixels the screen shows', () => {
    expect(tileScale(0.2, 0.43)).toBeNull();
    expect(tileScale(0.25, 0.43)).toBe(0.25);
    expect(tileScale(0.5, 0.43)).toBe(0.5);
    expect(tileScale(2, 0.43)).toBe(1);
  });

  it('cover what the view shows and a margin, top row first, inside the frame', () => {
    const v = zoomView(1, [0.5, 0.5], output, table);
    const ts = tiles(v.visible, output, 1);
    const [x0, y0] = [Math.min(...ts.map((t) => t.x)), Math.min(...ts.map((t) => t.y))];
    const [x1, y1] = [Math.max(...ts.map((t) => t.x + t.w)), Math.max(...ts.map((t) => t.y + t.h))];
    expect(x0).toBeLessThanOrEqual(v.visible.x);
    expect(y0).toBeLessThanOrEqual(v.visible.y);
    expect(x1).toBeGreaterThanOrEqual(v.visible.x + v.visible.w);
    expect(y1).toBeGreaterThanOrEqual(v.visible.y + v.visible.h);
    expect(ts[0].y).toBe(y0);
    expect(ts.map((t) => t.y)).toEqual([...ts.map((t) => t.y)].sort((a, b) => a - b));
    // 512 output pixels square.
    expect(ts[0].w * output.w).toBeCloseTo(512);
    // The last column and row stop at the frame's edge.
    const edge = tiles({ x: 0.9, y: 0.9, w: 0.1, h: 0.1 }, output, 1);
    expect(Math.max(...edge.map((t) => t.x + t.w))).toBeCloseTo(1);
    expect(Math.max(...edge.map((t) => t.y + t.h))).toBeCloseTo(1);
    expect(edge.every((t) => t.w > 0 && t.h > 0)).toBe(true);
  });

  it('stay the same tiles while the view pans a little', () => {
    const at = (cx: number) => tiles(zoomView(1, [cx, 0.5], output, table).visible, output, 1);
    const a = at(0.5);
    const b = at(0.5 + 20 / output.w);
    expect(b.filter((t) => a.some((u) => u.x === t.x && u.y === t.y)).length).toBe(b.length);
  });
});
