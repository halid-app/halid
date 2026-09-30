import { countAccepted } from './frames';
import type { Frame } from './types';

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

/** What the export dialog tells the user (FR-LAB-12). */
export function exportSummary(frames: Frame[]) {
  const numbers = (state: Frame['state']) => frames.filter((f) => f.state === state).map((f) => f.n);
  const skipped = numbers('SKIPPED');
  const notAccepted = frames.filter((f) => f.state === 'CORRECTED' || f.state === 'AUTO').length;
  const accepted = countAccepted(frames);
  return {
    accepted,
    notAccepted,
    exportable: frames.length - skipped.length,
    corrected: frameRanges(numbers('CORRECTED')),
    auto: frameRanges(numbers('AUTO')),
    skipped: skipped.length ? frameRanges(skipped) : null,
  };
}

/** Frames written by an export: accepted only, or everything that isn't skipped. */
export const exportCount = (frames: Frame[], all: boolean) =>
  frames.filter((f) => f.state !== 'SKIPPED' && (all || f.state === 'ACCEPTED')).length;
