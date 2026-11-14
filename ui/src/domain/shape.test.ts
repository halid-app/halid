import { describe, expect, it } from 'vitest';
import { boxPixels, deviceSpan, pictureBox, placed, shownOutput } from './shape';

describe('the shape on show', () => {
  it('is the latest output’s, unless the picture on show has another: then that one’s, at the same long edge', () => {
    expect(shownOutput({ w: 6000, h: 4000 }, [1512, 1008])).toEqual({ w: 6000, h: 4000 });
    expect(shownOutput({ w: 6000, h: 4000 }, null)).toEqual({ w: 6000, h: 4000 });
    // Turned to portrait, the landscape picture still on show: its shape, not stretched.
    expect(shownOutput({ w: 4000, h: 6000 }, [1512, 1008])).toEqual({ w: 6000, h: 4000 });
    expect(shownOutput({ w: 6000, h: 4000 }, [1008, 1512])).toEqual({ w: 4000, h: 6000 });
  });
});

describe('a frame in its place on a strip', () => {
  const place = { w: 230, h: 153 };
  const close = (a: { x: number; y: number; w: number; h: number }, b: typeof a) =>
    expect([a.x, a.y, a.w, a.h].every((v, i) => Math.abs(v - [b.x, b.y, b.w, b.h][i]) < 1e-3)).toBe(true);

  it('fills it at the format’s shape, give or take 2%', () => {
    expect(placed({ w: 6000, h: 4000 }, place)).toEqual({ x: 0, y: 0, w: 1, h: 1 });
    expect(placed({ w: 5940, h: 4000 }, place)).toEqual({ x: 0, y: 0, w: 1, h: 1 });
  });

  it('shows another shape whole, as large as fits, in the middle: a portrait frame as tall as the others', () => {
    // 2:3 in 3:2: four ninths of the width, the film either side.
    close(placed({ w: 4000, h: 6000 }, { w: 1.5, h: 1 }), { x: 5 / 18, y: 0, w: 4 / 9, h: 1 });
    close(placed({ w: 4000, h: 4000 }, { w: 1.5, h: 1 }), { x: 1 / 6, y: 0, w: 2 / 3, h: 1 });
    // A panorama crop: as wide as the others, the film above and below.
    close(placed({ w: 6000, h: 2000 }, { w: 1.5, h: 1 }), { x: 0, y: 0.25, w: 1, h: 0.5 });
  });
});

describe('a box on whole device pixels', () => {
  it('has its ends on device pixels, at any pixel ratio, so what it shows is asked for at exactly its pixels', () => {
    expect(deviceSpan(10, 110, 2)).toEqual({ at: 10, size: 100, px: 200 });
    expect(deviceSpan(10.3, 110.3, 2)).toEqual({ at: 10.5, size: 100, px: 200 });
    // UI scale 125% on a 2× screen: a CSS pixel is 2.5 device pixels.
    const s = deviceSpan(101, 545, 2.5);
    expect([s.at * 2.5, s.px]).toEqual([253, 1110]);
    expect(s.size * 2.5).toBeCloseTo(s.px);
    // Neighbours meet without a gap or an overlap.
    const [a, b] = [deviceSpan(0, 33.3, 3), deviceSpan(33.3, 66.6, 3)];
    expect(a.at + a.size).toBeCloseTo(b.at);
  });

  it('a strip frame’s picture covers the pixels its shape gives it in its place', () => {
    expect(boxPixels(pictureBox({ w: 6000, h: 4000 }, { w: 444, h: 296 }, 2))).toEqual({ w: 888, h: 592 });
    // Turned to portrait in a landscape place: as tall as the place, four ninths of its width (197.3 CSS
    // pixels from 123.3), its edges on device pixels 247 and 641.
    expect(boxPixels(pictureBox({ w: 4000, h: 6000 }, { w: 444, h: 296 }, 2))).toEqual({ w: 394, h: 592 });
  });
});
