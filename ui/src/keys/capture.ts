// The next key pressed as an action's new key (FR-KEY-06): the Keys dialog waits, the dispatcher hands it over.
import type { Chord } from './chord';

let waiting: ((chord: Chord | null) => void) | null = null;

/** `take` gets the chord, or null for Esc, which cancels. */
export function captureNextKey(take: (chord: Chord | null) => void): () => void {
  waiting = take;
  return () => {
    if (waiting === take) waiting = null;
  };
}

/** False when nothing waits, so the key runs. */
export function handOver(chord: Chord): boolean {
  const take = waiting;
  if (!take) return false;
  waiting = null;
  const esc = chord.code === 'Escape' && !chord.ctrl && !chord.alt && !chord.shift;
  take(esc ? null : chord);
  return true;
}
