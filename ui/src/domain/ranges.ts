import type { ReviewMode } from './types';

/** [1,2,3,5,7,8] → "1–3, 5, 7–8"; empty → "—". */
export function frameRanges(ns: readonly number[]): string {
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

/** "STRIP 3/6 · 13–18": the strip the active frame is on, of `n` frames `per` strip, and its frames; "FRAME 14/36" one a page. */
export function stripInfo(n: number, per: number, active: number, word = 'strip') {
  const st = Math.floor(active / per);
  const count = Math.ceil(n / per);
  const [first, last] = [st * per + 1, Math.min(n, st * per + per)];
  return `${word.toUpperCase()} ${st + 1}/${count}${per > 1 ? ` · ${first}–${last}` : ''}`;
}

/** The frames each of Review's layouts shows (§5.1), which ↑ ↓ page through and accept strip takes. */
export const REVIEW_PAGES = {
  grid: { word: 'strip', accept: 'accept strip', size: (per: number) => per },
  // shortcut: a page keeps to a strip only where 3 or 2 divides it (every named format); page within strips once Other can be set.
  strip: { word: 'page', accept: 'accept page', size: (per: number) => (per % 3 === 0 ? 3 : 2) },
  single: { word: 'frame', accept: 'accept & next', size: () => 1 },
} as const satisfies Record<ReviewMode, { word: string; accept: string; size: (per: number) => number }>;
