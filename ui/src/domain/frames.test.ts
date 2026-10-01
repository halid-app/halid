import { describe, expect, it } from 'vitest';
import * as F from './frames';
import type { Frame, FrameState } from './types';

const frame = (n: number, state: FrameState = 'AUTO', d = 0): Frame => ({
  n,
  state,
  steps: { d, c: 0, m: 0, y: 0, k: 0 },
  mock: { cast: { d: 0, c: 0, m: 0, y: 0, k: 0 }, seed: 1 },
});
const roll = (states: FrameState[]) => states.map((s, i) => frame(i + 1, s));
const states = (fr: Frame[]) => fr.map((f) => f.state);

describe('applyStep', () => {
  it('adds steps, marks the frame CORRECTED, and back to AUTO at zero', () => {
    let fr = roll(['AUTO']);
    fr = F.applyStep(fr, 0, 'd', 1);
    expect(fr[0].steps.d).toBe(1);
    expect(fr[0].state).toBe('CORRECTED');
    fr = F.applyStep(fr, 0, 'd', -1);
    expect(fr[0].state).toBe('AUTO');
  });

  it('clamps D/C/M/Y to ±40 and K to ±10', () => {
    let fr = roll(['AUTO']);
    fr = F.applyStep(fr, 0, 'd', 100);
    fr = F.applyStep(fr, 0, 'k', -100);
    expect(fr[0].steps).toMatchObject({ d: 40, k: -10 });
  });

  it('puts an accepted frame back to CORRECTED (FR-LAB-07)', () => {
    const fr = F.applyStep(roll(['ACCEPTED']), 0, 'c', 1);
    expect(fr[0].state).toBe('CORRECTED');
  });

  it('only replaces the changed frame, so memoised frames skip re-rendering', () => {
    const fr = roll(['AUTO', 'AUTO']);
    const next = F.applyStep(fr, 1, 'm', 1);
    expect(next[0]).toBe(fr[0]);
    expect(next[1]).not.toBe(fr[1]);
  });
});

describe('accepting', () => {
  it('Enter accepts, and nextOpen skips skipped frames', () => {
    const fr = F.accept(roll(['AUTO', 'SKIPPED', 'SKIPPED', 'AUTO']), 0);
    expect(fr[0].state).toBe('ACCEPTED');
    expect(F.nextOpen(fr, 1)).toBe(3);
    expect(F.nextOpen(fr, 4)).toBe(4);
  });

  it('accepts a skipped frame too, which unskips it', () => {
    expect(F.accept(roll(['SKIPPED']), 0)[0].state).toBe('ACCEPTED');
  });

  it('leaves an accepted frame untouched', () => {
    const fr = roll(['ACCEPTED']);
    expect(F.accept(fr, 0)).toBe(fr);
  });

  it('Space toggles accepted in place, and unskips to AUTO or CORRECTED', () => {
    expect(F.toggleAccept(roll(['AUTO']), 0)[0].state).toBe('ACCEPTED');
    expect(F.toggleAccept(roll(['ACCEPTED']), 0)[0].state).toBe('AUTO');
    expect(F.toggleAccept(roll(['SKIPPED']), 0)[0].state).toBe('AUTO');
    expect(F.toggleAccept([frame(1, 'SKIPPED', 2)], 0)[0].state).toBe('CORRECTED');
  });

  it('⇧↵ accepts the whole strip except skipped frames', () => {
    const { frames, start } = F.acceptStrip(roll(['AUTO', 'AUTO', 'SKIPPED', 'CORRECTED', 'AUTO', 'AUTO']), 4, 3);
    expect(start).toBe(3);
    expect(states(frames)).toEqual(['AUTO', 'AUTO', 'SKIPPED', 'ACCEPTED', 'ACCEPTED', 'ACCEPTED']);
  });

  it('Ctrl ⇧↵ copies steps to frames that are not accepted or skipped', () => {
    const fr = roll(['CORRECTED', 'AUTO', 'ACCEPTED', 'SKIPPED', 'CORRECTED']);
    fr[0] = frame(1, 'CORRECTED', 3);
    const { frames, count } = F.applyToRemaining(fr, 0);
    expect(count).toBe(2);
    expect(frames.map((f) => f.steps.d)).toEqual([3, 3, 0, 0, 3]);
    expect(states(frames)).toEqual(['CORRECTED', 'CORRECTED', 'ACCEPTED', 'SKIPPED', 'CORRECTED']);
  });
});

describe('copy, skip and reset', () => {
  it('= copies the previous frame and does nothing on the first', () => {
    const fr = [frame(1, 'CORRECTED', 2), frame(2)];
    expect(F.copyPrevious(fr, 1)[1].steps.d).toBe(2);
    expect(F.copyPrevious(fr, 0)).toBe(fr);
  });

  it('X skips, and unskips back to its open state', () => {
    const skipped = F.toggleSkip([frame(1, 'CORRECTED', 1)], 0);
    expect(skipped[0].state).toBe('SKIPPED');
    expect(F.toggleSkip(skipped, 0)[0].state).toBe('CORRECTED');
  });

  it('⌫ resets to AUTO with zero steps', () => {
    const fr = F.resetFrame([frame(1, 'ACCEPTED', 5)], 0);
    expect(fr[0]).toMatchObject({ state: 'AUTO', steps: { d: 0 } });
  });
});

describe('counts', () => {
  it('counts states and knows when a roll is done', () => {
    const fr = roll(['ACCEPTED', 'SKIPPED', 'CORRECTED', 'AUTO']);
    expect(F.stateCounts(fr)).toEqual({ accepted: 1, corrected: 1, auto: 1, skipped: 1 });
    expect(F.isRollDone(fr)).toBe(false);
    expect(F.isRollDone(roll(['ACCEPTED', 'SKIPPED']))).toBe(true);
  });
});
