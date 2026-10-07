import { describe, expect, it } from 'vitest';
import { followTarget, type ItemBox } from './scroll';

/** A grid of `cols` items per row, rows `h` tall, after scrolling by `scrolled`. */
const grid = (n: number, cols: number, h: number, scrolled: number): ItemBox[] =>
  Array.from({ length: n }, (_, i) => {
    const top = Math.floor(i / cols) * h - scrolled;
    return { index: i, top, bottom: top + h - 10, left: (i % cols) * 300 };
  });

describe('half-page scrolling moves the selection like nvim', () => {
  it('keeps the selection while it is still on screen', () => {
    expect(followTarget(grid(20, 1, 100, 200), 400, 3, 1)).toBeNull();
  });

  it('jumps to the top row when the selection scrolls off going down', () => {
    expect(followTarget(grid(20, 1, 100, 200), 400, 0, 1)).toBe(2);
  });

  it('jumps to the bottom row going up', () => {
    // Rows 2–5 on screen; the selection, row 9, is below.
    expect(followTarget(grid(20, 1, 100, 200), 400, 9, -1)).toBe(5);
  });

  it('keeps its column in a grid (the sleeves)', () => {
    // Three per row; the selection is in the middle column of the first row.
    expect(followTarget(grid(30, 3, 100, 300), 400, 1, 1)).toBe(10);
  });

  it('does nothing when nothing is fully on screen', () => {
    expect(followTarget(grid(3, 1, 1000, 100), 400, 0, 1)).toBeNull();
  });
});
