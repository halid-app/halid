import { describe, expect, it } from 'vitest';
import { steppedText } from './undo';

const by = { d: 2, c: 0, m: -1, y: 0, k: 0, s: 0 };

describe('what an undo says it did (FR-LAB-11)', () => {
  it('names the change and its frames', () => {
    expect(steppedText(true, [14], { type: 'decision', decision: 'accept' }, 'c41')).toBe('Undid accept on frame 14');
    expect(steppedText(false, [13, 14, 15, 16, 18], { type: 'decision', decision: 'skip' }, 'c41')).toBe(
      'Redid skip on frames 13–16, 18',
    );
    expect(steppedText(true, [15], { type: 'steps', by }, 'c41')).toBe('Undid D+2 M−1 on frame 15');
    expect(steppedText(true, [15], { type: 'steps', by }, 'bw')).toBe('Undid D+2 on frame 15');
    expect(steppedText(true, [2, 3], { type: 'frames' }, 'c41')).toBe('Undid a change on frames 2–3');
    expect(steppedText(false, [], { type: 'variant' }, 'c41')).toBe('Redid a change to every frame');
  });
});
