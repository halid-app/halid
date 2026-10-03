// The settings' controls as the UI shows them (SPEC §9.3). What each one is
// (its scope, its range or choices, its paste group) comes from the
// backend's catalog, the settings registry; its words and where it sits are
// here, one entry per control.
import type { Control, PasteGroup, Scope, Surface, Unit } from '../backend/contract.gen';

/**
 * Where a control sits: one of Edit's sidebar tabs, the roll page's
 * Conversion section, or Preferences (SPEC §10.2, §10.5).
 */
export type Place = 'base' | 'levels' | 'frame' | 'conversion' | 'preferences';

interface ControlText {
  label: string;
  place: Place;
  /** A choice's words, by its name in the catalog. */
  choices?: Readonly<Record<string, string>>;
  /** A toggle's words when on and off, where On/Off won't do. */
  toggle?: { on: string; off: string };
}

const POINT = { place: 'levels' } as const;

export const CONTROLS = {
  process: { label: 'Process', place: 'conversion', choices: { c41: 'C-41', bw: 'B&W' } },
  bwSource: { label: 'B&W made from', place: 'conversion', choices: { luminance: 'Luminance', r: 'Red', g: 'Green', b: 'Blue' } },
  baseMode: { label: 'Film base', place: 'base', choices: { auto: 'Auto', manual: 'Manual' } },
  levelsFrom: { label: 'Auto levels from', place: 'conversion', choices: { roll: 'Whole roll', frame: 'Each frame' } },
  clipLow: { label: 'Shadows', place: 'levels' },
  clipHigh: { label: 'Highlights', place: 'levels' },
  levels: { label: 'Black & white', place: 'levels', choices: { auto: 'Auto', locked: 'Locked' } },
  blackR: { label: 'Black R', ...POINT },
  blackG: { label: 'Black G', ...POINT },
  blackB: { label: 'Black B', ...POINT },
  whiteR: { label: 'White R', ...POINT },
  whiteG: { label: 'White G', ...POINT },
  whiteB: { label: 'White B', ...POINT },
  fineTuneLinked: { label: 'Channels', place: 'levels', toggle: { on: 'Linked', off: 'Separate' } },
  perspective: { label: 'Perspective', place: 'frame', choices: { auto: 'Auto', off: 'Off' } },
  orientation: {
    label: 'Orientation',
    place: 'frame',
    choices: { format: 'Format', landscape: 'Landscape', portrait: 'Portrait' },
  },
  straighten: { label: 'Straighten', place: 'frame' },
  rotate: { label: 'Rotate', place: 'frame', choices: { '0': '0°', '90': '90°', '180': '180°', '270': '270°' } },
  flip: { label: 'Flip', place: 'frame' },
  stepDensity: { label: 'Density step', place: 'preferences' },
  stepColor: { label: 'Colour step', place: 'preferences' },
  stepContrast: { label: 'Contrast step', place: 'preferences' },
  stepSaturation: { label: 'Saturation step', place: 'preferences' },
  coarseMultiplier: { label: 'Shift multiplier', place: 'preferences', choices: { '2': '×2', '4': '×4', '8': '×8', '10': '×10' } },
  invertDensity: { label: 'Invert density', place: 'preferences' },
  invertColor: { label: 'Invert colour', place: 'preferences' },
  keyPreset: { label: 'Correction keys', place: 'preferences', choices: { letters: 'Letters', numpad: 'Numpad' } },
  previewRendering: { label: 'Preview rendering', place: 'preferences', choices: { auto: 'Auto', gpu: 'GPU', cpu: 'CPU' } },
  beforeShows: { label: 'Before/after shows', place: 'preferences', choices: { auto: 'Auto', uncorrected: 'Uncorrected' } },
} as const satisfies Record<Control, ControlText>;

/** How a range's numbers are written after the value. */
export const UNITS = { density: 'D', percent: '%', degrees: '°', times: '×' } as const satisfies Record<Unit, string>;

/** Where each scope's settings are changed, for "set it there" messages. */
export const SCOPES = {
  variant: 'for every frame',
  frame: 'for each frame',
  preferences: 'in Preferences',
} as const satisfies Record<Scope, string>;

/** The paste dialog's groups (FR-ROLL-02). */
export const PASTE_GROUPS = {
  lab: 'Lab steps',
  levels: 'Levels',
  geometry: 'Straighten, rotate, flip',
} as const satisfies Record<PasteGroup, string>;

/** What a sampled region lies on, as the eyedropper's bar says it. */
export const SURFACES = {
  rebate: 'Rebate',
  image: 'Image area',
  hole: 'Sprocket hole',
  holder: 'Holder',
} as const satisfies Record<Surface, string>;

/** A choice's words; every choice in the catalog has some (checked in the tests). */
export function choiceLabel(control: Control, choice: string): string | undefined {
  const text: ControlText = CONTROLS[control];
  return text.choices?.[choice];
}
