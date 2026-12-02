// The exposure verdict in words (the core's, `halid-state::verdict`), and the histogram, from a render's statistics (§9.4).
import type { Remedy, RenderStats, StepEffect, Tone, Verdict } from '../backend/contract.gen';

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
  /** The verdict's pips: that end clips. */
  clipsLo: boolean;
  clipsHi: boolean;
}

export interface Assessment {
  /** None before a render. */
  tone: Tone | null;
  /** "Looks bright", "Balanced", "Shadows clipping 3.4%". */
  word: string;
  /** "Looks bright · +0.8 EV". */
  text: string;
  /** Flagged (dark, bright or clipping): shown in white rather than grey. */
  warn: boolean;
  remedies: Remedy[];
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

export function histogramData(stats: RenderStats, verdict: Verdict): HistogramData {
  return {
    channels: channelPaths(stats.histogram),
    lo: stats.clipLow,
    hi: stats.clipHigh,
    ev: stats.ev,
    clipsLo: verdict.clipsLow,
    clipsHi: verdict.clipsHigh,
  };
}

/** Before a frame's first render: empty wells, and no verdict. */
export const EMPTY_HISTOGRAM: HistogramData = { channels: [], lo: 0, hi: 0, ev: 0, clipsLo: false, clipsHi: false };
export const NOT_RENDERED: Assessment = {
  tone: null,
  word: 'Not rendered yet',
  text: 'Not rendered yet',
  warn: false,
  remedies: [],
};

export const clipPct = (v: number) => `${(v * 100).toFixed(1)}%`;

/** EV rounded to 0.1 with a sign: "+0.8", "−1.2", "±0.0". */
export function formatEv(ev: number): string {
  const r = Math.round(ev * 10) / 10;
  return `${r > 0 ? '+' : r < 0 ? '−' : '±'}${Math.abs(r).toFixed(1)}`;
}

/** Each tone's word; a clipping one says how much instead of the EV. */
const TONES: Record<Tone, { word: (s: RenderStats) => string; ev: boolean }> = {
  shadowsClipping: { word: (s) => `Shadows clipping ${clipPct(s.clipLow)}`, ev: false },
  highlightsClipping: { word: (s) => `Highlights clipping ${clipPct(s.clipHigh)}`, ev: false },
  dark: { word: () => 'Looks dark', ev: true },
  bright: { word: () => 'Looks bright', ev: true },
  balanced: { word: () => 'Balanced', ev: true },
};

export function assess(stats: RenderStats, verdict: Verdict): Assessment {
  const tone = TONES[verdict.tone];
  const word = tone.word(stats);
  return {
    tone: verdict.tone,
    word,
    text: tone.ev ? `${word} · ${formatEv(stats.ev)} EV` : word,
    warn: verdict.tone !== 'balanced',
    remedies: verdict.remedies,
  };
}

export const EFFECTS: Record<StepEffect, string> = {
  lighter: 'lighter',
  darker: 'darker',
  lessContrast: 'less contrast',
};

/** What to try, each step as `name` puts it: "Try S (lighter) or D (less contrast)"; "No clipping" when balanced. */
export function tryText(a: Assessment, name: (r: Remedy) => string, after = ''): string {
  if (!a.tone) return '';
  return a.remedies.length ? `Try ${a.remedies.map(name).join(' or ')}${after}` : 'No clipping';
}
