import { describe, expect, it } from 'vitest';
import { placed, shownOutput } from './shape';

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

  it('fills it at the format’s shape, give or take 2%', () => {
    expect(placed({ w: 6000, h: 4000 }, place)).toEqual(place);
    expect(placed({ w: 5940, h: 4000 }, place)).toEqual(place);
  });

  it('shows another shape whole, as large as fits: a portrait frame as tall as the others', () => {
    expect(placed({ w: 4000, h: 6000 }, place)).toEqual({ w: 102, h: 153 });
    expect(placed({ w: 4000, h: 4000 }, place)).toEqual({ w: 153, h: 153 });
    // A panorama crop: as wide as the others.
    expect(placed({ w: 6000, h: 2000 }, place)).toEqual({ w: 230, h: 77 });
  });
});
