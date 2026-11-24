// The mock's fake pipeline, in place of the real one (SPEC §9.4): photos
// come from picsum.photos, a frame's look is faked with CSS filters (D brightness, C/M/Y a multiply tint, K contrast), and its
// histogram is generated. Each frame has a cast: how far its auto result is
// off, which its Lab steps can cancel.
import type { FineTune, LabCorrection, RenderStats } from '../backend/contract.gen';
import { hash, rng } from './rng';

/** What a folder's RAW files look like to the mock: the photos, and the casts and histograms. */
export interface PixelKeys {
  photo: string;
  pixels: string;
}

/** One frame's fake pixels: its cast, and a seed for its histogram. */
export interface MockPixels {
  cast: LabCorrection;
  seed: number;
  /** Shot at night: dark. */
  night: boolean;
}

/** Night frames, by the pixels they're drawn from: CineStill 22, which detection is unsure of. */
const NIGHT: Readonly<Record<string, readonly number[]>> = { cs: [22] };

/** The prototype's frame generator: the same draws in the same order, so every cast agrees. */
export function mockPixels(key: string, n: number, bw: boolean): MockPixels[] {
  const r = rng(hash(key));
  const ri = (a: number, b: number) => a + Math.floor(r() * (b - a + 1));
  return Array.from({ length: n }, (_, i) => {
    const cast: LabCorrection = {
      d: ri(-2, 2),
      c: bw ? 0 : ri(-3, 3),
      m: bw ? 0 : ri(-3, 3),
      y: bw ? 0 : ri(-3, 3),
      k: ri(-1, 1),
      s: 0,
    };
    return { cast, seed: ri(1, 99999), night: NIGHT[key]?.includes(i + 1) ?? false };
  });
}

const KEYS = ['d', 'c', 'm', 'y', 'k', 's'] as const;

/** Deviation from neutral: the cast plus the steps (just the cast without them, before). */
const effective = (cast: LabCorrection, lab: LabCorrection | null): LabCorrection => {
  const e = { d: 0, c: 0, m: 0, y: 0, k: 0, s: 0 };
  for (const k of KEYS) e[k] = cast[k] + (lab ? lab[k] : 0);
  return e;
};

export function look(cast: LabCorrection, lab: LabCorrection | null, bw: boolean, night = false) {
  const e = effective(cast, lab);
  let br = (1 - e.d * 0.035) * (night ? 0.42 : 1);
  const ct = 1 + e.k * 0.07;
  const rf = 1 - 0.03 * e.c;
  const gf = 1 - 0.03 * e.m;
  const bf = 1 - 0.03 * e.y;
  const mx = Math.max(rf, gf, bf);
  br *= mx;
  const tint = bw
    ? '#ffffff'
    : `rgb(${Math.round((rf / mx) * 255)},${Math.round((gf / mx) * 255)},${Math.round((bf / mx) * 255)})`;
  // S: 2.5% of saturation per step, −40 grey (SPEC §5.2).
  const sat = bw ? ' grayscale(1)' : e.s ? ` saturate(${Math.max(0, 1 + e.s * 0.025).toFixed(3)})` : '';
  return { filter: `brightness(${br.toFixed(3)}) contrast(${ct.toFixed(3)})${sat}`, tint };
}

/** The plain inversion a before can show (FR-VIEW-01): flat, cool and pale. */
export const plainInversion = (bw: boolean) => ({
  filter: `brightness(1.12) contrast(0.6) saturate(0.6)${bw ? ' grayscale(1)' : ''}`,
  tint: bw ? '#ffffff' : 'rgb(150,188,255)',
});

/**
 * Where a render clips at one end, as an SVG mask: a few blobs, as much of
 * the frame as the statistics say clips there.
 */
export function clipMaskUrl(seed: number, fraction: number, end: 'shadows' | 'highlights'): string {
  const g = rng(seed * 13 + (end === 'shadows' ? 1 : 2));
  const n = 3 + Math.floor(g() * 4);
  const r = Math.sqrt((fraction * 10000) / n / Math.PI);
  const blobs = Array.from(
    { length: fraction > 0 ? n : 0 },
    () => `<circle cx="${(10 + g() * 80).toFixed(1)}" cy="${(10 + g() * 80).toFixed(1)}" r="${r.toFixed(2)}"/>`,
  );
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" preserveAspectRatio="none">${blobs.join('')}</svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

/**
 * A flat-field frame's light, `w` × `h`: `middle` out to `from` of the way to
 * the corners, then falling off to `corner`. `attrs` go on the `<svg>`.
 */
const flatLight = (w: number, h: number, [from, middle]: [number, string], corner: string, attrs: string) =>
  `data:image/svg+xml,${encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" ${attrs} viewBox="0 0 ${w} ${h}">` +
      `<radialGradient id="f" r="0.75"><stop offset="${from}" stop-color="${middle}"/><stop offset="1" stop-color="${corner}"/></radialGradient>` +
      `<rect width="${w}" height="${h}" fill="url(#f)"/></svg>`,
  )}`;

/** A flat-field frame as the camera saw it: the bare light, falling off a little to the corners. */
export const FLAT_FIELD_URL = flatLight(150, 100, [0.4, '#ebe8e3'], '#c4c0ba', 'preserveAspectRatio="none"');

/**
 * A flat-field file's picture, as the app's check makes it (SPEC §9.4's
 * `flat`): the bare light balanced on its brightest, white in the middle and
 * falling off to the corners by as much as the file's own lens and light do.
 */
export function flatPictureUrl(path: string, portrait: boolean): string {
  const edge = Math.round(180 + rng(hash(path))() * 36);
  const [w, h] = portrait ? [400, 600] : [600, 400];
  return flatLight(w, h, [0.3, '#fff'], `rgb(${edge},${edge},${edge})`, `width="${w}" height="${h}"`);
}

export function photoUrl(photo: string, index: number, aspect: number, big = false): string {
  const w = big ? 1600 : 720;
  return `https://picsum.photos/seed/fc${photo}${index}/${w}/${Math.round(w / aspect)}`;
}

/** The histogram a render would find: 64 bins per channel over the output range. */
export function stats(
  seed: number,
  cast: LabCorrection,
  lab: LabCorrection | null,
  bw: boolean,
  fineTune: FineTune = { black: [0, 0, 0], white: [0, 0, 0], linked: true },
  night = false,
): RenderStats {
  const g = rng(seed * 7 + 3);
  const peaks = [0, 1, 2].map(() => ({ m: 20 + g() * 24, s: 4 + g() * 9, w: 0.4 + g() }));
  const e = effective(cast, lab);
  const channels = bw ? [0] : [e.c, e.m, e.y];
  const spread = 1 + e.k * 0.09;
  let lo = 0;
  let hi = 0;
  const data = channels.map((cv) => {
    const shift = e.d * 1.6 + cv * 1.2 + (night ? 15 : 0);
    const bins: number[] = [];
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
      else bins.push(v);
    }
    lo = Math.max(lo, a / tot);
    hi = Math.max(hi, b / tot);
    let sw = 0;
    let si = 0;
    bins.forEach((v, i) => {
      sw += v;
      si += v * i;
    });
    return { bins, mean: sw ? si / sw : 32 };
  });
  const mean = data.reduce((t, d) => t + d.mean, 0) / data.length;
  // The mock's frames are positives already: their negative's density is
  // made up, the output turned round (dense highlights) between levels like
  // a C-41 roll's.
  const levels = {
    lo: [0.16, 0.19, 0.22] as [number, number, number],
    hi: [1.86, 1.81, 1.76] as [number, number, number],
  };
  const density = data.map((d, c) => {
    const out = new Array<number>(64).fill(0);
    d.bins.forEach((v, i) => {
      const dn = levels.lo[c] + (1 - i / 63) * (levels.hi[c] - levels.lo[c]);
      out[Math.min(63, Math.max(0, Math.round((dn / 2.2) * 63)))] += v;
    });
    return out;
  });
  // The points drawn: the levels moved by the fine-tune, as the pipeline does.
  const points = {
    lo: levels.lo.map((v, c) => v + fineTune.black[c]) as [number, number, number],
    hi: levels.hi.map((v, c) => v + fineTune.white[c]) as [number, number, number],
  };
  return {
    histogram: data.map((d) => d.bins),
    clipLow: lo,
    clipHigh: hi,
    ev: (mean - 32) / 8,
    levels,
    points,
    density,
  };
}
