import type { FrameState, Roll, StepKey, Steps } from './types';

export const STEP_KEYS: readonly StepKey[] = ['d', 'c', 'm', 'y', 'k'];
export const ZERO_STEPS: Steps = { d: 0, c: 0, m: 0, y: 0, k: 0 };

/** ±40 for D/C/M/Y, ±10 for K (SPEC §5.2). */
export const stepLimit = (k: StepKey) => (k === 'k' ? 10 : 40);

export const STEP_NAMES = {
  d: 'Density',
  c: 'Cyan',
  m: 'Magenta',
  y: 'Yellow',
  k: 'Contrast',
} as const satisfies Record<StepKey, string>;

/** Signed step text with a real minus sign: "+2", "−1", "0". */
export const signed = (v: number) => (v > 0 ? `+${v}` : v < 0 ? `−${-v}` : '0');

export const isZero = (s: Steps) => STEP_KEYS.every((k) => !s[k]);

/** The state a frame falls back to when it is not accepted or skipped. */
export const openState = (s: Steps): FrameState => (isZero(s) ? 'AUTO' : 'CORRECTED');

/** C, M and Y do nothing on B&W rolls (FR-LAB-13). */
export const isInactive = (r: Pick<Roll, 'bw'>, k: StepKey) => r.bw && (k === 'c' || k === 'm' || k === 'y');

export interface ReadoutPart {
  key: StepKey;
  label: string;
  value: string;
  zero: boolean;
  inactive: boolean;
}

export const readout = (r: Pick<Roll, 'bw'>, s: Steps): ReadoutPart[] =>
  STEP_KEYS.map((k) => ({
    key: k,
    label: k.toUpperCase(),
    value: signed(s[k]),
    zero: !s[k],
    inactive: isInactive(r, k),
  }));

/** "D+2 M−1" for tooltips and compact text; inactive channels are left out. */
export const readoutText = (r: Pick<Roll, 'bw'>, s: Steps) =>
  readout(r, s)
    .filter((p) => !p.inactive)
    .map((p) => p.label + p.value)
    .join(' ');

/** Only the non-zero, active corrections: "D−2 C+2 Y−2 K+1", or "" when all are zero. */
export const correctionsText = (r: Pick<Roll, 'bw'>, s: Steps) =>
  readout(r, s)
    .filter((p) => !p.zero && !p.inactive)
    .map((p) => p.label + p.value)
    .join(' ');
