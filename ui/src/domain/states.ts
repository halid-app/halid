// Frame states as the UI shows them; which state a frame is in is the backend's.
import type { Blank, FrameEdit, FrameState } from '../backend/contract.gen';

/** Written out as text, never as a colour alone. */
export const STATE_LABELS = {
  auto: 'AUTO',
  corrected: 'CORRECTED',
  accepted: 'ACCEPTED',
  skipped: 'SKIPPED',
} as const satisfies Record<FrameState, string>;

/** What the analysis found a frame it skipped to be (FR-LAB-19). */
const FOUND = { unexposed: 'BLANK', leader: 'LEADER' } as const satisfies Record<Blank, string>;

/** A frame's state as its badge writes it: one the analysis skipped says what it found. */
export function stateLabel(edit: Pick<FrameEdit, 'state' | 'skipBy'>): string {
  const by = edit.skipBy;
  return edit.state === 'skipped' && typeof by === 'object' ? FOUND[by.app] : STATE_LABELS[edit.state];
}

/** Detection wasn't sure where the frame lies: CHECK CROP until its corners are placed (FR-GEO-01). */
export const checkCrop = (edit: FrameEdit) => edit.geometry.corners?.origin === 'unsure';

export function stateCounts(states: readonly FrameState[]) {
  const c = { accepted: 0, corrected: 0, auto: 0, skipped: 0 };
  for (const s of states) c[s]++;
  return c;
}

export const countAccepted = (states: readonly FrameState[]) => states.filter((s) => s === 'accepted').length;

/** "14/36 accepted": of the frames these states are of, `of` when they may be fewer (a variant's, of its scan's). */
export const acceptedText = (states: readonly FrameState[], of = states.length) =>
  `${countAccepted(states)}/${of} accepted`;

/** "14/34 accepted · 2 skipped", of the frames not skipped; "34 accepted · 2 skipped" once every frame is decided. Of `of` frames when the states may be fewer (a variant's, of its scan's). */
export function progressText(states: readonly FrameState[], of = states.length): string {
  const c = stateCounts(states);
  const open = of - c.skipped;
  const accepted = c.accepted < open ? `${c.accepted}/${open} accepted` : `${c.accepted} accepted`;
  return c.skipped ? `${accepted} · ${c.skipped} skipped` : accepted;
}

/** Every frame is either accepted or skipped. */
export const isDone = (states: readonly FrameState[]) => states.every((s) => s === 'accepted' || s === 'skipped');

/** The first frame at or after `from` that isn't skipped (may be `states.length`). */
export function nextOpen(states: readonly FrameState[], from: number): number {
  let n = from;
  while (n < states.length && states[n] === 'skipped') n++;
  return n;
}
