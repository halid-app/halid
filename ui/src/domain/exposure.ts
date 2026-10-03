// The exposure verdict, shared by the Review bar, the frame captions and the
// Edit deck (handoff: "Exposure verdict"), and the histogram drawn from a
// render's statistics (SPEC §9.4: computed in Rust, faked by the mock).
import type { RenderStats } from '../backend/contract.gen';

export interface HistogramChannel {
  label: string;
  /** SVG path in a 192×64 viewBox. */
  path: string;
}

export interface HistogramData {
  channels: HistogramChannel[];
  /** Share of pixels clipped at the black / white end, 0–1. */
  lo: number;
  hi: number;
  /** Mean tone relative to middle grey, in EV. */
  ev: number;
}

export interface Assessment {
  /** The verdict word: "Looks bright", "Balanced", "Shadows clipping 3.4%". */
  word: string;
  /** Full verdict: "Looks bright · +0.8 EV". */
  text: string;
  /** What to try: "Try −D (lighter) or −K". */
  sub: string;
  /** Flagged (dark, bright or clipping): shown in white rather than grey. */
  warn: boolean;
}

/** Histograms as SVG paths in a 192×64 viewBox, every channel to one scale: R, G and B, or L for one. */
export function channelPaths(histogram: readonly (readonly number[])[]): HistogramChannel[] {
  const labels = histogram.length === 1 ? ['L'] : ['R', 'G', 'B'];
  const max = Math.max(...histogram.flat(), Number.MIN_VALUE);
  const n = Math.max(1, (histogram[0]?.length ?? 1) - 1);
  return histogram.map((bins, c) => ({
    label: labels[c] ?? String(c + 1),
    path:
      'M0,64 ' +
      bins.map((v, i) => `L${((i * 192) / n).toFixed(1)},${(64 - (v / max) * 58).toFixed(1)}`).join(' ') +
      ' L192,64 Z',
  }));
}

/** A render's histogram as SVG paths. */
export function histogramData(stats: RenderStats): HistogramData {
  return {
    channels: channelPaths(stats.histogram),
    lo: stats.clipLow,
    hi: stats.clipHigh,
    ev: stats.ev,
  };
}

/** Before a frame's first render: empty wells, and no verdict. */
export const EMPTY_HISTOGRAM: HistogramData = { channels: [], lo: 0, hi: 0, ev: 0 };
export const NOT_RENDERED: Assessment = { word: 'Not rendered yet', text: 'Not rendered yet', sub: '', warn: false };

const CLIP = 0.03;
const EV_LIMIT = 0.7;

export const clipPct = (v: number) => `${(v * 100).toFixed(1)}%`;

/** EV rounded to 0.1 with a sign: "+0.8", "−1.2", "±0.0". */
export function formatEv(ev: number): string {
  const r = Math.round(ev * 10) / 10;
  return `${r > 0 ? '+' : r < 0 ? '−' : '±'}${Math.abs(r).toFixed(1)}`;
}

/** Order of checks: shadow clipping, highlight clipping, dark, bright, balanced. */
export function assess(h: HistogramData): Assessment {
  const ev = `${formatEv(h.ev)} EV`;
  if (h.lo > CLIP) {
    const word = `Shadows clipping ${clipPct(h.lo)}`;
    return { word, text: word, sub: 'Try −D (lighter) or −K', warn: true };
  }
  if (h.hi > CLIP) {
    const word = `Highlights clipping ${clipPct(h.hi)}`;
    return { word, text: word, sub: 'Try +D (darker) or −K', warn: true };
  }
  if (h.ev < -EV_LIMIT)
    return { word: 'Looks dark', text: `Looks dark · ${ev}`, sub: 'Mean tone below middle grey', warn: true };
  if (h.ev > EV_LIMIT)
    return { word: 'Looks bright', text: `Looks bright · ${ev}`, sub: 'Mean tone above middle grey', warn: true };
  return { word: 'Balanced', text: `Balanced · ${ev}`, sub: 'No clipping', warn: false };
}

/** A clipping pip is lit when more than 3% of pixels clip at that end. */
export const clips = (share: number) => share > CLIP;
