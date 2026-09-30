// The prototype's fake pipeline. Until the Rust previews land (SPEC §9.4),
// a frame's look is faked with CSS filters (D brightness, C/M/Y a multiply
// tint, K contrast), photos come from picsum.photos and histograms are
// generated. Everything here is replaced by the real pipeline.
import { fmt } from '../domain/formats';
import { STEP_KEYS } from '../domain/steps';
import type { HistogramData } from '../domain/exposure';
import type { Frame, Roll, Steps } from '../domain/types';
import { rng } from './rng';

/** Extra adjustments from the Edit tabs: brightness, contrast, saturation. */
export interface ExtraLook {
  b: number;
  c: number;
  s: number;
}

export interface Look {
  filter: string;
  tint: string;
  opacity: number;
}

/** Deviation from neutral: the frame's cast plus its steps (or just the cast, before). */
const effective = (f: Frame, before: boolean): Steps => {
  const e = { d: 0, c: 0, m: 0, y: 0, k: 0 };
  for (const k of STEP_KEYS) e[k] = f.mock.cast[k] + (before ? 0 : f.steps[k]);
  return e;
};

export function look(r: Pick<Roll, 'bw'>, f: Frame, before = false, x?: ExtraLook): Look {
  const e = effective(f, before);
  let br = (1 - e.d * 0.035) * (x ? x.b : 1);
  const ct = (1 + e.k * 0.07) * (x ? x.c : 1);
  const rf = 1 - 0.03 * e.c;
  const gf = 1 - 0.03 * e.m;
  const bf = 1 - 0.03 * e.y;
  const mx = Math.max(rf, gf, bf);
  br *= mx;
  const sat = r.bw ? ' grayscale(1)' : x ? ` saturate(${x.s.toFixed(2)})` : '';
  const tint = r.bw
    ? '#ffffff'
    : `rgb(${Math.round((rf / mx) * 255)},${Math.round((gf / mx) * 255)},${Math.round((bf / mx) * 255)})`;
  return {
    filter: `brightness(${br.toFixed(3)}) contrast(${ct.toFixed(3)})${sat}`,
    tint,
    opacity: f.state === 'SKIPPED' ? 0.28 : 1,
  };
}

export function photoUrl(r: Pick<Roll, 'id' | 'format'>, f: Pick<Frame, 'n'>, big = false): string {
  const w = big ? 1600 : 720;
  return `https://picsum.photos/seed/fc${r.id}${f.n}/${w}/${Math.round(w / fmt(r).ar)}`;
}

export function histogram(r: Pick<Roll, 'bw'>, f: Frame, before = false): HistogramData {
  const g = rng(f.mock.seed * 7 + 3);
  const peaks = [0, 1, 2].map(() => ({ m: 20 + g() * 24, s: 4 + g() * 9, w: 0.4 + g() }));
  const e = effective(f, before);
  const chs: [string, number][] = r.bw
    ? [['L', 0]]
    : [
        ['R', e.c],
        ['G', e.m],
        ['B', e.y],
      ];
  const spread = 1 + e.k * 0.09;
  let lo = 0;
  let hi = 0;
  let max = 0;
  const data = chs.map(([label, cv]) => {
    const shift = e.d * 1.6 + cv * 1.2;
    const arr: number[] = [];
    let tot = 0;
    let a = 0;
    let b = 0;
    for (let x = -30; x < 94; x++) {
      let v = 0;
      for (const p of peaks) {
        const mu = 32 + (p.m - 32) * spread - shift;
        const sd = p.s * spread;
        v += p.w * Math.exp(-((x - mu) ** 2) / (2 * sd * sd));
      }
      tot += v;
      if (x < 0) a += v;
      else if (x > 63) b += v;
      else arr.push(v);
    }
    lo = Math.max(lo, a / tot);
    hi = Math.max(hi, b / tot);
    for (const v of arr) max = Math.max(max, v);
    let sw = 0;
    let si = 0;
    arr.forEach((v, i) => {
      sw += v;
      si += v * i;
    });
    return { label, arr, mean: sw ? si / sw : 32 };
  });
  const mean = data.reduce((t, d) => t + d.mean, 0) / data.length;
  return {
    channels: data.map((d) => ({
      label: d.label,
      path:
        'M0,64 ' +
        d.arr.map((v, i) => `L${((i * 192) / 63).toFixed(1)},${(64 - (v / max) * 58).toFixed(1)}`).join(' ') +
        ' L192,64 Z',
    })),
    lo,
    hi,
    ev: (mean - 32) / 8,
  };
}
