// Frame states as the UI shows them: badges, counts and progress. Which
// state a frame is in is the backend's to decide (halid-state).
import type { FrameEdit, FrameState } from '../backend/contract.gen';

/** Written out as text, never as a colour alone (hard rule 4). */
export const STATE_LABELS = {
  auto: 'AUTO',
  corrected: 'CORRECTED',
  accepted: 'ACCEPTED',
  skipped: 'SKIPPED',
} as const satisfies Record<FrameState, string>;

/** Detection wasn't sure where the frame lies: CHECK CROP until its corners are placed (FR-GEO-01). */
export const checkCrop = (edit: FrameEdit) => edit.geometry.corners?.origin === 'unsure';

export function stateCounts(states: readonly FrameState[]) {
  const c = { accepted: 0, corrected: 0, auto: 0, skipped: 0 };
  for (const s of states) c[s]++;
  return c;
}

export const countAccepted = (states: readonly FrameState[]) => states.filter((s) => s === 'accepted').length;

/** Every frame is either accepted or skipped. */
export const isDone = (states: readonly FrameState[]) => states.every((s) => s === 'accepted' || s === 'skipped');

/** The first frame at or after `from` that isn't skipped (may be `states.length`). */
export function nextOpen(states: readonly FrameState[], from: number): number {
  let n = from;
  while (n < states.length && states[n] === 'skipped') n++;
  return n;
}
