// The Lab steps as the UI writes them (SPEC §5.2): "D+2 M−1".
import type { FilmType, LabControl, LabCorrection, StepConvention } from '../backend/contract.gen';

export const STEP_KEYS = ['d', 'c', 'm', 'y', 'k', 's'] as const satisfies readonly LabControl[];

/** How the steps group, on the keys and in Edit's Lab tab (SPEC §7.2): TONE and COLOUR. */
export const STEP_GROUPS = {
  tone: ['d', 'k', 's'],
  colour: ['c', 'm', 'y'],
} as const satisfies Record<string, readonly LabControl[]>;

export const STEP_NAMES = {
  d: 'Density',
  c: 'Cyan',
  m: 'Magenta',
  y: 'Yellow',
  k: 'Contrast',
  s: 'Saturation',
} as const satisfies Record<LabControl, string>;

/** What + and − do to the picture, in the default sign convention (FR-LAB-05). */
export const STEP_EFFECTS = {
  d: ['darker', 'lighter'],
  k: ['more contrast', 'less contrast'],
  s: ['more saturated', 'less saturated'],
  c: ['more cyan', 'more red'],
  m: ['more magenta', 'more green'],
  y: ['more yellow', 'more blue'],
} as const satisfies Record<LabControl, readonly [string, string]>;

/** With the convention turned round, + does the other thing: D by the density sign, C M Y by the colour sign. */
export const turnedRound = (k: LabControl, invert: { density: boolean; color: boolean }) =>
  k === 'd' ? invert.density : k === 'c' || k === 'm' || k === 'y' ? invert.color : false;

/** A step's command, up or down: `lab.density.increase`, `lab.cyan.decrease`, … */
export type CorrectionId = `lab.${Lowercase<(typeof STEP_NAMES)[LabControl]>}.${'increase' | 'decrease'}`;

export const correctionCommand = (k: LabControl, direction: 1 | -1) =>
  `lab.${STEP_NAMES[k].toLowerCase()}.${direction > 0 ? 'increase' : 'decrease'}` as CorrectionId;

/** For a recipe's steps, as stored (FR-LAB-05); a frame's come read already (`FrameView.steps`). */
export const readSteps = (convention: Pick<StepConvention, 'invertDensity' | 'invertColor'>, s: LabCorrection) => {
  const d = convention.invertDensity ? -1 : 1;
  const c = convention.invertColor ? -1 : 1;
  return { ...s, d: s.d * d, c: s.c * c, m: s.m * c, y: s.y * c };
};

/** Signed step text with a real minus sign: "+2", "−1", "0". */
export const signed = (v: number) => (v > 0 ? `+${v}` : v < 0 ? `−${-v}` : '0');

/** C, M, Y and S do nothing on B&W (FR-LAB-13); the backend refuses them. */
export const isInactive = (film: FilmType, k: LabControl) => film === 'bw' && k !== 'd' && k !== 'k';

export interface ReadoutPart {
  key: LabControl;
  label: string;
  value: string;
  zero: boolean;
  inactive: boolean;
}

export const readout = (film: FilmType, s: LabCorrection): ReadoutPart[] =>
  STEP_KEYS.map((k) => ({
    key: k,
    label: k.toUpperCase(),
    value: signed(s[k]),
    zero: !s[k],
    inactive: isInactive(film, k),
  }));

/** "D+2 C0 M−1 Y0 K0" for tooltips and compact text; inactive channels are left out. */
export const readoutText = (film: FilmType, s: LabCorrection) =>
  readout(film, s)
    .filter((p) => !p.inactive)
    .map((p) => p.label + p.value)
    .join(' ');

/** Only the non-zero, active corrections: "D−2 C+2 Y−2 K+1", or "" when all are zero. */
export const correctionsText = (film: FilmType, s: LabCorrection) =>
  readout(film, s)
    .filter((p) => !p.zero && !p.inactive)
    .map((p) => p.label + p.value)
    .join(' ');

/** The colour steps, zeros too: "C−1 M0 Y−1" (Pick neutral). */
export const colourText = (s: LabCorrection) =>
  STEP_GROUPS.colour.map((k) => `${k.toUpperCase()}${signed(s[k])}`).join(' ');
