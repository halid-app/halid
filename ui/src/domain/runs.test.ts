import { describe, expect, it } from 'vitest';
import { continues, RUN_MS } from './runs';

describe('a run of changes, one step to undo (FR-LAB-11)', () => {
  it('a key pressed again within a second, or held, goes on; anything else begins one', () => {
    const last = { id: 'move 2', at: 10_000 };
    expect(continues(last, 'move 2', false, 10_000 + RUN_MS - 1)).toBe(true);
    expect(continues(last, 'move 2', false, 10_000 + RUN_MS)).toBe(false);
    expect(continues(last, 'move 2', true, 10_000 + 5 * RUN_MS)).toBe(true);
    expect(continues(last, 'move 1', false, 10_001)).toBe(false);
    expect(continues(null, 'move 2', true, 10_001)).toBe(false);
  });

  it('a drag is one, however slow; the next drag is another', () => {
    const [one, two] = [Symbol('drag'), Symbol('drag')];
    expect(continues({ id: one, at: 0 }, one, true, 60_000)).toBe(true);
    expect(continues({ id: one, at: 0 }, two, true, 1)).toBe(false);
  });
});
