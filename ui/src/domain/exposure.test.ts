import { describe, expect, it } from 'vitest';
import { assess, formatEv, histogramData, type HistogramData } from './exposure';
import { correctionsText } from './steps';

const h = (p: Partial<HistogramData>): HistogramData => ({ channels: [], lo: 0, hi: 0, ev: 0, ...p });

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
  it('checks shadow clipping, highlight clipping, dark, bright, then balanced', () => {
    expect(assess(h({ lo: 0.034, hi: 0.2, ev: -2 }))).toMatchObject({
      word: 'Shadows clipping 3.4%',
      sub: 'Try −D (lighter) or −K',
      warn: true,
    });
    expect(assess(h({ hi: 0.05, ev: 2 }))).toMatchObject({
      word: 'Highlights clipping 5.0%',
      sub: 'Try +D (darker) or −K',
    });
    expect(assess(h({ ev: -0.9 }))).toMatchObject({ word: 'Looks dark', text: 'Looks dark · −0.9 EV', warn: true });
    expect(assess(h({ ev: 0.8 }))).toMatchObject({ word: 'Looks bright', text: 'Looks bright · +0.8 EV', warn: true });
    expect(assess(h({ ev: -0.3 }))).toEqual({
      word: 'Balanced',
      text: 'Balanced · −0.3 EV',
      sub: 'No clipping',
      warn: false,
    });
  });

  it('clipping at exactly 3% and ±0.7 EV are not flagged', () => {
    expect(assess(h({ lo: 0.03, ev: 0.7 })).warn).toBe(false);
    expect(assess(h({ ev: -0.7 })).warn).toBe(false);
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
    const h = histogramData({
      histogram: [
        [0, 1],
        [0, 2],
        [0, 0],
      ],
      clipLow: 0.01,
      clipHigh: 0,
      ev: 0.5,
      levels: null,
      points: null,
      density: [],
    });
    expect(h.channels.map((c) => c.label)).toEqual(['R', 'G', 'B']);
    expect(h.channels[1].path).toBe('M0,64 L0.0,64.0 L192.0,6.0 L192,64 Z');
    expect(h.channels[0].path).toBe('M0,64 L0.0,64.0 L192.0,35.0 L192,64 Z');
    expect(h).toMatchObject({ lo: 0.01, hi: 0, ev: 0.5 });
  });

  it('labels a B&W render L', () => {
    expect(
      histogramData({
        histogram: [[1]],
        clipLow: 0,
        clipHigh: 0,
        ev: 0,
        levels: null,
        points: null,
        density: [],
      }).channels.map((c) => c.label),
    ).toEqual(['L']);
  });
});
