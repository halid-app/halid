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

function stateCounts(states: readonly FrameState[]) {
  const c = { accepted: 0, corrected: 0, auto: 0, skipped: 0 };
  for (const s of states) c[s]++;
  return c;
}

export const countAccepted = (states: readonly FrameState[]) => states.filter((s) => s === 'accepted').length;

const decided = (s: FrameState) => s === 'accepted' || s === 'skipped';

/** "14/34 accepted · 2 skipped", of the frames not skipped; "34 accepted · 2 skipped" once every frame is decided. Of `of` frames when the states may be fewer (a variant's, of its scan's). */
export function progressText(states: readonly FrameState[], of = states.length): string {
  const c = stateCounts(states);
  const open = of - c.skipped;
  const accepted = c.accepted < open ? `${c.accepted}/${open} accepted` : `${c.accepted} accepted`;
  return c.skipped ? `${accepted} · ${c.skipped} skipped` : accepted;
}

/** Every frame is either accepted or skipped. */
export const isDone = (states: readonly FrameState[]) => states.every(decided);

/** "14/34 accepted · 2 skipped", of the frames not skipped; "34 accepted · 2 skipped" once every frame is decided. Of `of` frames when the states may be fewer (a variant's, of its scan's). */
export function progressText(states: readonly FrameState[], of = states.length): string {
  const c = stateCounts(states);
  const open = of - c.skipped;
  const accepted = c.accepted < open ? `${c.accepted}/${open} accepted` : `${c.accepted} accepted`;
  return c.skipped ? `${accepted} · ${c.skipped} skipped` : accepted;
}

/** What N and Alt+N jump to (§7.4), and what they say when no frame is one. */
export const LOOK_FOR = {
  undecided: { is: (edit: FrameEdit) => !decided(edit.state), none: 'Every frame is accepted or skipped' },
  checkCrop: { is: checkCrop, none: 'No frame is marked CHECK CROP' },
} as const satisfies Record<string, { is: (edit: FrameEdit) => boolean; none: string }>;

/** The first of `n` frames after `from` that `is`, round the end to the start, `from` last; -1 when none is. */
export function nextWhere(n: number, from: number, is: (i: number) => boolean): number {
  for (let k = 1; k <= n; k++) {
    const i = (from + k) % n;
    if (is(i)) return i;
  }
  return -1;
}

/** The first frame at or after `from` that isn't skipped (may be `states.length`). */
export function nextOpen(states: readonly FrameState[], from: number): number {
  let n = from;
  while (n < states.length && states[n] === 'skipped') n++;
  return n;
}
