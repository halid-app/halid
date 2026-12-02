import { describe, expect, it } from 'vitest';
import type { RenderStats, Verdict } from '../backend/contract.gen';
import { assess, formatEv, histogramData, NOT_RENDERED, tryText } from './exposure';
import { correctionsText } from './steps';

const stats = (p: Partial<RenderStats>): RenderStats => ({
  histogram: [],
  clipLow: 0,
  clipHigh: 0,
  ev: 0,
  levels: null,
  points: null,
  density: [],
  ...p,
});
const verdict = (p: Partial<Verdict>): Verdict => ({
  tone: 'balanced',
  clipsLow: false,
  clipsHigh: false,
  remedies: [],
  ...p,
});

describe('formatEv', () => {
  it('rounds to 0.1 with a sign, and ± for zero', () => {
    expect(formatEv(0.8)).toBe('+0.8');
    expect(formatEv(-1.23)).toBe('−1.2');
    expect(formatEv(0)).toBe('±0.0');
    expect(formatEv(0.04)).toBe('±0.0');
    expect(formatEv(-0.04)).toBe('±0.0');
  });
});

describe('assess', () => {
  it('words the core’s verdict: a clipping one says how much, the others the EV', () => {
    expect(assess(stats({ clipLow: 0.034, ev: -2 }), verdict({ tone: 'shadowsClipping' }))).toMatchObject({
      word: 'Shadows clipping 3.4%',
      text: 'Shadows clipping 3.4%',
      warn: true,
    });
    expect(assess(stats({ clipHigh: 0.05 }), verdict({ tone: 'highlightsClipping' })).word).toBe(
      'Highlights clipping 5.0%',
    );
    expect(assess(stats({ ev: -0.9 }), verdict({ tone: 'dark' }))).toMatchObject({
      word: 'Looks dark',
      text: 'Looks dark · −0.9 EV',
      warn: true,
    });
    expect(assess(stats({ ev: -0.3 }), verdict({}))).toMatchObject({
      word: 'Balanced',
      text: 'Balanced · −0.3 EV',
      warn: false,
    });
  });
});

describe('tryText', () => {
  const dark = assess(
    stats({ clipLow: 0.05 }),
    verdict({
      tone: 'shadowsClipping',
      remedies: [
        { control: 'd', direction: 'increase', effect: 'lighter' },
        { control: 'k', direction: 'decrease', effect: 'lessContrast' },
      ],
    }),
  );

  it('names each step as it is asked to, the likeliest first', () => {
    expect(tryText(dark, (r) => `${r.control}${r.direction === 'increase' ? '+' : '−'} (${r.effect})`)).toBe(
      'Try d+ (lighter) or k− (lessContrast)',
    );
    expect(tryText(dark, (r) => r.effect, ' in Edit')).toBe('Try lighter or lessContrast in Edit');
  });

  it('says there is no clipping when balanced, and nothing before a render', () => {
    expect(tryText(assess(stats({}), verdict({})), () => '?')).toBe('No clipping');
    expect(tryText(NOT_RENDERED, () => '?')).toBe('');
  });
});

describe('correctionsText', () => {
  it('lists only the non-zero, active corrections', () => {
    expect(correctionsText('c41', { d: -2, c: 2, m: 0, y: -2, k: 1, s: 0 })).toBe('D−2 C+2 Y−2 K+1');
    expect(correctionsText('c41', { d: 0, c: 0, m: 0, y: 0, k: 0, s: 0 })).toBe('');
    expect(correctionsText('bw', { d: 1, c: 3, m: 0, y: 0, k: 0, s: 0 })).toBe('D+1');
  });
});

describe('histogramData', () => {
  it("draws a render's bins, every channel to the tallest bin", () => {
    const h = histogramData(
      stats({
        histogram: [
          [0, 1],
          [0, 2],
          [0, 0],
        ],
        clipLow: 0.01,
        ev: 0.5,
      }),
      verdict({ clipsHigh: true }),
    );
    expect(h.channels.map((c) => c.label)).toEqual(['R', 'G', 'B']);
    expect(h.channels[1].path).toBe('M0,64 L0.0,64.0 L192.0,6.0 L192,64 Z');
    expect(h.channels[0].path).toBe('M0,64 L0.0,64.0 L192.0,35.0 L192,64 Z');
    expect(h).toMatchObject({ lo: 0.01, hi: 0, ev: 0.5, clipsLo: false, clipsHi: true });
  });

  it('labels a B&W render L', () => {
    expect(histogramData(stats({ histogram: [[1]] }), verdict({})).channels.map((c) => c.label)).toEqual(['L']);
  });
});
