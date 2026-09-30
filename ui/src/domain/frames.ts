// Frame-state rules for Lab mode (SPEC §5.3, handoff "Accepting"). Every
// function is pure: it returns a new frames array, replacing only the frames
// it changes, so memoised frame components skip the rest.
import { isZero, openState, stepLimit, ZERO_STEPS } from './steps';
import type { Frame, StepKey } from './types';

const replace = (frames: Frame[], i: number, next: Frame) => frames.map((f, j) => (j === i ? next : f));

export function applyStep(frames: Frame[], i: number, k: StepKey, amount: number): Frame[] {
  const f = frames[i];
  const lim = stepLimit(k);
  const steps = { ...f.steps, [k]: Math.max(-lim, Math.min(lim, f.steps[k] + amount)) };
  // Any edit, even to an accepted frame, puts it back to AUTO/CORRECTED (FR-LAB-07).
  return replace(frames, i, { ...f, steps, state: openState(steps) });
}

/** The first frame at or after `from` that isn't skipped (may be frames.length). */
export function nextOpen(frames: Frame[], from: number): number {
  let n = from;
  while (n < frames.length && frames[n].state === 'SKIPPED') n++;
  return n;
}

export function accept(frames: Frame[], i: number): Frame[] {
  const f = frames[i];
  return f.state === 'SKIPPED' || f.state === 'ACCEPTED' ? frames : replace(frames, i, { ...f, state: 'ACCEPTED' });
}

/** Space: accepted ↔ open in place; a skipped frame unskips to AUTO or CORRECTED. */
export function toggleAccept(frames: Frame[], i: number): Frame[] {
  const f = frames[i];
  const state = f.state === 'SKIPPED' || f.state === 'ACCEPTED' ? openState(f.steps) : 'ACCEPTED';
  return replace(frames, i, { ...f, state });
}

/** ⇧↵: accept every frame of the strip holding frame `i` that isn't skipped. */
export function acceptStrip(frames: Frame[], i: number, per: number): { frames: Frame[]; start: number } {
  const start = Math.floor(i / per) * per;
  const out = frames.map((f, j) =>
    j >= start && j < start + per && f.state !== 'SKIPPED' && f.state !== 'ACCEPTED'
      ? { ...f, state: 'ACCEPTED' as const }
      : f,
  );
  return { frames: out, start };
}

/** Ctrl ⇧↵: copy frame `i`'s steps to every frame that isn't accepted or skipped. */
export function applyToRemaining(frames: Frame[], i: number): { frames: Frame[]; count: number } {
  const src = frames[i].steps;
  let count = 0;
  const out = frames.map((f, j) => {
    if (j === i || f.state === 'ACCEPTED' || f.state === 'SKIPPED') return f;
    count++;
    const steps = { ...src };
    return { ...f, steps, state: openState(steps) };
  });
  return { frames: out, count };
}

/** =: copy the previous frame's steps. */
export function copyPrevious(frames: Frame[], i: number): Frame[] {
  if (i === 0) return frames;
  const steps = { ...frames[i - 1].steps };
  return replace(frames, i, { ...frames[i], steps, state: openState(steps) });
}

/** X: skip, or unskip back to AUTO/CORRECTED. */
export function toggleSkip(frames: Frame[], i: number): { frames: Frame[]; skipped: boolean } {
  const f = frames[i];
  const skipped = f.state !== 'SKIPPED';
  return { frames: replace(frames, i, { ...f, state: skipped ? 'SKIPPED' : openState(f.steps) }), skipped };
}

/** ⌫: back to auto. */
export function resetFrame(frames: Frame[], i: number): Frame[] {
  const f = frames[i];
  if (isZero(f.steps) && f.state === 'AUTO') return frames;
  return replace(frames, i, { ...f, steps: { ...ZERO_STEPS }, state: 'AUTO' });
}

export const countAccepted = (frames: Frame[]) => frames.filter((f) => f.state === 'ACCEPTED').length;

/** Every frame is either accepted or skipped. */
export const isRollDone = (frames: Frame[]) => frames.every((f) => f.state === 'ACCEPTED' || f.state === 'SKIPPED');

export function stateCounts(frames: Frame[]) {
  const c = { accepted: 0, corrected: 0, auto: 0, skipped: 0 };
  for (const f of frames) {
    if (f.state === 'ACCEPTED') c.accepted++;
    else if (f.state === 'CORRECTED') c.corrected++;
    else if (f.state === 'AUTO') c.auto++;
    else c.skipped++;
  }
  return c;
}
