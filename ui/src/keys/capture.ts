// Taking the next key pressed as an action's new key (FR-KEY-06) instead of
// running it. The Keys dialog waits; the dispatcher hands the key over.
import type { Chord } from './chord';

let waiting: ((chord: Chord | null) => void) | null = null;

/**
 * Take the next key pressed, a modifier on its own aside, instead of
 * running it: `take` gets its chord, or null for Esc, which cancels.
 * Returns the way to stop waiting.
 */
export function captureNextKey(take: (chord: Chord | null) => void): () => void {
  waiting = take;
  return () => {
    if (waiting === take) waiting = null;
  };
}

/** Give a key to what waits for one. False when nothing waits, so the key runs. */
export function handOver(chord: Chord): boolean {
  const take = waiting;
  if (!take) return false;
  waiting = null;
  const esc = chord.code === 'Escape' && !chord.ctrl && !chord.alt && !chord.shift;
  take(esc ? null : chord);
  return true;
}
