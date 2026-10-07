// Crop mode's box as the hand moves it (SPEC §10.2): what the frame keeps
// of it is the backend's; these say where the hand put it.
import { describe, expect, it } from 'vitest';
import { dragCorner, edgeHold } from './crop';

const size = [3000, 2000] as const;
const box = { x: 0.2, y: 0.2, w: 0.5, h: 0.5 };
const aspect = (box.w * size[0]) / (box.h * size[1]);

describe('a corner dragged', () => {
  it('grows the box from the opposite corner, at its aspect', () => {
    const c = dragCorner(box, 'br', [0.9, 0.95], aspect, size);
    expect([c.x, c.y]).toEqual([0.2, 0.2]);
    expect((c.w * size[0]) / (c.h * size[1])).toBeCloseTo(aspect, 6);
    expect(c.w).toBeGreaterThan(box.w);
  });

  it('past the corner it holds, stays on its side at its smallest instead of flipping over', () => {
    const c = dragCorner(box, 'br', [0.05, 0.05], aspect, size);
    expect([c.x, c.y]).toEqual([0.2, 0.2]);
    expect(c.w).toBeCloseTo(0.02, 6);
    const tl = dragCorner(box, 'tl', [0.95, 0.95], aspect, size);
    expect([tl.x + tl.w, tl.y + tl.h]).toEqual([0.7, 0.7]);
  });
});

describe('an edge dragged', () => {
  it('holds the opposite side on its line', () => {
    expect(edgeHold(box, 'right')).toEqual({ type: 'side', side: 'left', at: 0.2 });
    expect(edgeHold(box, 'up')).toEqual({ type: 'side', side: 'bottom', at: 0.7 });
  });
});
