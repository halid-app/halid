// A frame's state as its badge writes it (hard rule 4): one the analysis
// skipped says what it found (FR-LAB-19).
import { describe, expect, it } from 'vitest';
import { acceptedText, stateLabel } from './states';

describe('state labels', () => {
  it('a frame the analysis skipped says what it found; the operator’s says SKIPPED', () => {
    expect(stateLabel({ state: 'skipped', skipBy: { app: 'unexposed' } })).toBe('BLANK');
    expect(stateLabel({ state: 'skipped', skipBy: { app: 'leader' } })).toBe('LEADER');
    expect(stateLabel({ state: 'skipped', skipBy: 'operator' })).toBe('SKIPPED');
    expect(stateLabel({ state: 'auto', skipBy: 'operator' })).toBe('AUTO');
  });
});

describe('accepted frames', () => {
  it('counts them of the frames, or of more when the states are fewer', () => {
    expect(acceptedText(['accepted', 'auto', 'accepted', 'skipped'])).toBe('2/4 accepted');
    expect(acceptedText(['accepted'], 36)).toBe('1/36 accepted');
  });
});
