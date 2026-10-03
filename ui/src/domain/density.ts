// Densities as the UI writes them: the film base, and the levels.
import type { Levels } from '../backend/contract.gen';

const CHANNELS = ['R', 'G', 'B'] as const;

/** A linear transmittance (the base the backend keeps, relative to full scale) as density. */
export const densityOf = (linear: number) => -Math.log10(Math.max(linear, 1e-6));

/** A base as densities: "R 0.214 · G 0.482 · B 0.713"; a dash before there is one. */
export const baseText = (rgb: readonly number[] | null | undefined) =>
  rgb ? rgb.map((v, i) => `${CHANNELS[i]} ${densityOf(v).toFixed(3)}`).join(' · ') : '—';

/** One channel's levels: "0.16–1.86". */
export const levelText = (levels: Levels, c: number) => `${levels.lo[c].toFixed(2)}–${levels.hi[c].toFixed(2)}`;

/** Levels per channel: "R 0.16–1.86  G 0.19–1.81  B 0.22–1.76"; a dash before a render. */
export const levelsText = (levels: Levels | null | undefined) =>
  levels ? CHANNELS.map((ch, c) => `${ch} ${levelText(levels, c)}`).join('  ') : '—';
