// A frame's state as its badge writes it: one the analysis skipped says what it found (FR-LAB-19).
import { describe, expect, it } from 'vitest';
import { nextWhere, progressText, stateLabel } from './states';

describe('state labels', () => {
  it('a frame the analysis skipped says what it found; the operator’s says SKIPPED', () => {
    expect(stateLabel({ state: 'skipped', skipBy: { app: 'unexposed' } })).toBe('BLANK');
    expect(stateLabel({ state: 'skipped', skipBy: { app: 'leader' } })).toBe('LEADER');
    expect(stateLabel({ state: 'skipped', skipBy: 'operator' })).toBe('SKIPPED');
    expect(stateLabel({ state: 'auto', skipBy: 'operator' })).toBe('AUTO');
  });
});

describe('progress', () => {
  it('counts the accepted of the frames not skipped, and reads as done once every frame is decided', () => {
    expect(progressText(['accepted', 'auto', 'accepted', 'skipped'])).toBe('2/3 accepted · 1 skipped');
    expect(progressText(['accepted'], 36)).toBe('1/36 accepted');
    expect(progressText(['accepted', 'skipped', 'accepted'])).toBe('2 accepted · 1 skipped');
    expect(progressText(['accepted', 'accepted'])).toBe('2 accepted');
  });
});

describe('the next frame that is one', () => {
  it('goes round the end, the frame it starts from last', () => {
    const marked = [false, true, false, true];
    expect(nextWhere(4, 1, (i) => marked[i])).toBe(3);
    expect(nextWhere(4, 3, (i) => marked[i])).toBe(1);
    expect(nextWhere(4, 0, (i) => i === 0)).toBe(0);
    expect(nextWhere(4, 0, () => false)).toBe(-1);
  });
});
