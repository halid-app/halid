import type { FrameState } from '../backend/contract.gen';
import { countAccepted } from './states';

/** [1,2,3,5,7,8] → "1–3, 5, 7–8"; empty → "—". */
export function frameRanges(ns: number[]): string {
  const out: string[] = [];
  let start: number | null = null;
  let prev = 0;
  const flush = () => {
    if (start !== null) out.push(start === prev ? `${start}` : `${start}–${prev}`);
  };
  for (const n of ns) {
    if (start === null) start = prev = n;
    else if (n === prev + 1) prev = n;
    else {
      flush();
      start = prev = n;
    }
  }
  flush();
  return out.join(', ') || '—';
}

/** What the export dialog tells the user (FR-LAB-12), from each frame's state in frame order. */
export function exportSummary(states: readonly FrameState[]) {
  const numbers = (state: FrameState) => states.flatMap((s, i) => (s === state ? [i + 1] : []));
  const skipped = numbers('skipped');
  const notAccepted = states.filter((s) => s === 'corrected' || s === 'auto').length;
  return {
    accepted: countAccepted(states),
    notAccepted,
    exportable: states.length - skipped.length,
    corrected: frameRanges(numbers('corrected')),
    auto: frameRanges(numbers('auto')),
    skipped: skipped.length ? frameRanges(skipped) : null,
  };
}

/** Frames written by an export: accepted only, or everything that isn't skipped. */
export const exportCount = (states: readonly FrameState[], all: boolean) =>
  states.filter((s) => s !== 'skipped' && (all || s === 'accepted')).length;
