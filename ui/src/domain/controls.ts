// Each control's words and place; what it is comes from the backend's settings registry (SPEC §9.3).
import type {
  BeforeShows,
  Control,
  ControlKind,
  ControlValue,
  KeyPreset,
  Scope,
  Surface,
  Unit,
} from '../backend/contract.gen';

/** Edit's sidebar tabs, the roll page's Conversion, Preferences, or the export settings (SPEC §10.2, §10.5, §10.6). */
export type Place = 'base' | 'levels' | 'frame' | 'conversion' | 'preferences' | 'export';

/** Words that depend on the value: by choice name, or `on` and `off` for a toggle. */
type ByValue = Readonly<Record<string, string>>;

export interface ControlText {
  label: string;
  place: Place;
  /** Its name in the tab row's changes (`TabDiff`): "LV Locked". Empty for the value alone; none to leave it out. */
  short?: string;
  /** What it does, on its label (`LabelTip`); by value where that changes it. */
  tip?: string | ByValue;
  choices?: ByValue;
  /** A toggle's words when on and off, where On/Off won't do. */
  toggle?: { on: string; off: string };
  /** A line under the control on what its value does, by value. */
  notes?: ByValue;
  /** Choices shown but not offered, the registry not having them, and why: E-6. */
  unavailable?: Readonly<Record<string, { label: string; why: string }>>;
}

const POINT = { place: 'levels' } as const;

const CLIP_TIP = (end: string, to: string) =>
  `How much of the ${end} detail may turn pure ${to}, on every frame. Higher is punchier.`;

export const CONTROLS = {
  process: {
    label: 'Process',
    place: 'conversion',
    choices: { c41: 'C-41', bw: 'B&W' },
    unavailable: { e6: { label: 'E-6 · not supported yet', why: 'E-6 slide film is not supported yet' } },
  },
  bwSource: {
    label: 'B&W made from',
    place: 'conversion',
    choices: { luminance: 'Luminance', r: 'Red', g: 'Green', b: 'Blue' },
    notes: {
      luminance: 'All three camera channels, weighted like the eye — the most natural grey.',
      r: 'Only the red channel — often hides stains, dye residue and blue-sensitive scratches.',
      g: 'Only the green channel — usually the sharpest, least noisy channel.',
      b: 'Only the blue channel — shows the most grain; rarely useful.',
    },
  },
  baseMode: {
    label: 'Film base',
    place: 'base',
    short: 'BASE',
    choices: { auto: 'Auto', manual: 'Manual' },
    tip: {
      auto: 'Measured from the unexposed edge of every frame. Choose Manual to pick a patch yourself.',
      manual: 'Measured from a patch of unexposed film you picked. Applies to every frame.',
    },
  },
  levelsFrom: { label: 'Auto levels from', place: 'conversion', choices: { roll: 'Whole roll', frame: 'Each frame' } },
  clipLow: { label: 'Shadows', place: 'levels', short: 'CLIP LO', tip: CLIP_TIP('darkest', 'black') },
  clipHigh: { label: 'Highlights', place: 'levels', short: 'CLIP HI', tip: CLIP_TIP('brightest', 'white') },
  levels: {
    label: 'Black & white',
    place: 'levels',
    short: 'LV',
    choices: { auto: 'Auto', locked: 'Locked' },
    tip: {
      auto: 'Found automatically, from the whole roll or from this frame as the roll page says. Lock to freeze them.',
      locked: 'Frozen at the values shown: the roll’s levels changing won’t move them.',
    },
  },
  blackR: { label: 'Black R', short: 'BKR', ...POINT },
  blackG: { label: 'Black G', short: 'BKG', ...POINT },
  blackB: { label: 'Black B', short: 'BKB', ...POINT },
  whiteR: { label: 'White R', short: 'WHR', ...POINT },
  whiteG: { label: 'White G', short: 'WHG', ...POINT },
  whiteB: { label: 'White B', short: 'WHB', ...POINT },
  fineTuneLinked: { label: 'Channels', place: 'levels', short: '', toggle: { on: 'Linked', off: 'Separate' } },
  perspective: {
    label: 'Perspective',
    place: 'frame',
    short: 'PERSP',
    choices: { auto: 'Auto · from corners', off: 'Off' },
  },
  straighten: { label: 'Straighten', place: 'frame', short: 'STR' },
  rotate: {
    label: 'Rotate',
    place: 'frame',
    short: 'ROT',
    choices: { '0': '0°', '90': '90°', '180': '180°', '270': '270°' },
  },
  flip: { label: 'Flip', place: 'frame', short: 'FLIP' },
  stepDensity: {
    label: 'Density step',
    place: 'preferences',
    tip: 'What one D step changes: print density at mid-grey. 0.05 is ⅙ stop.',
  },
  stepColor: {
    label: 'Colour step',
    place: 'preferences',
    tip: 'What one C, M or Y step changes: print density at mid-grey, in that colour. 0.02 is CC2.',
  },
  stepContrast: {
    label: 'Contrast step',
    place: 'preferences',
    tip: 'What one K step multiplies the print curve’s slope by.',
  },
  stepSaturation: {
    label: 'Saturation step',
    place: 'preferences',
    tip: 'What one S step adds to or takes from saturation.',
  },
  coarseMultiplier: {
    label: 'Shift multiplier',
    place: 'preferences',
    choices: { '2': '×2', '4': '×4', '8': '×8', '10': '×10' },
    tip: 'How many steps a correction key takes with Shift held.',
  },
  // FR-LAB-05: named for what + does; the sign turns the keys and the readouts round, never a render.
  invertDensity: {
    label: '+D makes the picture',
    place: 'preferences',
    toggle: { off: 'Darker', on: 'Lighter' },
    tip: 'Darker is the lab’s way: +D adds print density. Your frames keep their look either way.',
  },
  invertColor: {
    label: '+C makes the picture',
    place: 'preferences',
    toggle: { off: 'More cyan', on: 'Less cyan' },
    tip: '+C, +M and +Y add their colour, the lab’s way, or take it out. Your frames keep their look either way.',
  },
  keyPreset: { label: 'Key preset', place: 'preferences', choices: { letters: 'Letters', numpad: 'Numpad' } },
  previewRendering: {
    label: 'Preview rendering',
    place: 'preferences',
    choices: { auto: 'Auto', gpu: 'GPU', cpu: 'CPU' },
  },
  beforeShows: {
    label: 'Before/after shows',
    place: 'preferences',
    choices: { auto: 'Auto · corrections off', uncorrected: 'Uncorrected · plain inversion' },
  },
  editFilmstrip: {
    label: 'Filmstrip in Edit',
    place: 'preferences',
    tip: 'The roll as film under the picture, to see where you are and click to another frame. Hidden, the frame sits alone on its surround.',
  },
  skipBlanks: {
    label: 'Skip blank frames',
    place: 'preferences',
    tip: 'The analysis starts blank frames and fogged leader as Skipped. Once you change a frame’s skip, it’s yours.',
  },
  teachFromPlaced: {
    label: 'Placed corners guide the roll',
    place: 'preferences',
    tip: 'Corners you place by hand make that frame the frame reference, as “Use as frame reference” does: the roll’s frames to check are placed at its size.',
  },
  checkUpdates: {
    label: 'Check for updates',
    place: 'preferences',
    tip: 'At start, at most once a day, Halid asks GitHub for its latest release. Off, it makes no requests at all.',
  },
  theme: {
    label: 'Theme',
    place: 'preferences',
    choices: { auto: 'Auto', standard: 'Standard', highContrast: 'High contrast' },
    tip: 'Auto is high contrast while the system asks for more contrast.',
  },
  uiScale: {
    label: 'UI scale',
    place: 'preferences',
    choices: { '100': '100%', '125': '125%', '150': '150%', '175': '175%', '200': '200%' },
    tip: 'Text and controls, larger. The photos keep their sharpness: Edit’s 100% is still one image pixel per screen pixel.',
  },
  exportFormat: {
    label: 'Format',
    place: 'export',
    choices: { tiff16: 'TIFF 16-bit', jpeg: 'JPEG 8-bit' },
    tip: 'TIFF 16-bit keeps every tone for further editing. JPEG 8-bit is small and ready to share.',
  },
  exportCompression: {
    label: 'Compression',
    place: 'export',
    choices: { deflate: 'Deflate · lossless', none: 'None' },
    tip: 'Deflate makes files about a third smaller and loses nothing. None is only for software that can’t read compressed TIFFs.',
  },
  exportQuality: {
    label: 'Quality',
    place: 'export',
    tip: '92 looks the same as the original for nearly every photo. Below about 80, fine grain starts to smear.',
  },
  exportSpace: {
    label: 'Colour space',
    place: 'export',
    choices: { srgb: 'sRGB', adobergb: 'Adobe RGB', prophoto: 'ProPhoto' },
    tip: 'sRGB for the web, phones and sharing. Adobe RGB for print and most editing — the default. ProPhoto keeps every colour the film holds; use it only with 16-bit TIFF in a colour-managed editor.',
  },
  exportSize: {
    label: 'Size',
    place: 'export',
    choices: { full: 'Full', longEdge: 'Long edge' },
    tip: 'Full writes every pixel of the crop. Long edge scales the longer side to the pixels you type; it never enlarges.',
  },
  exportLongEdge: { label: 'Long edge', place: 'export' },
  exportMetadata: {
    label: 'Metadata',
    place: 'export',
    tip: 'Inside each file: the scanning camera’s details and when the frame was scanned (EXIF), and the roll’s stock, dates, film camera, lens and notes (XMP). Off, a file carries only its pixels and colour profile.',
  },
  exportDestination: {
    label: 'Where',
    place: 'export',
    choices: { beside: 'Beside the RAW files', folder: 'A folder…' },
    tip: 'Beside the RAW files writes into a folder named export in each scan’s own folder. A folder… sends every export to one folder you choose; it’s remembered.',
  },
  exportFolder: { label: 'Folder', place: 'export' },
  exportTemplate: { label: 'File name', place: 'export' },
  exportIfExists: {
    label: 'If a file exists',
    place: 'export',
    choices: { keepBoth: 'Keep both', skip: 'Skip', replace: 'Replace' },
    tip: 'Nothing is overwritten without this. Keep both adds _2 (or the next free number) to the new file. Skip leaves the old file and doesn’t write the frame. Replace writes over the old file.',
  },
} as const satisfies Record<Control, ControlText>;

export const PRESET_NAMES: Readonly<Record<KeyPreset, string>> = CONTROLS.keyPreset.choices;

/** The badge over a before (FR-VIEW-01), by what it shows. */
export const BEFORE_BADGE = {
  auto: 'BEFORE · AUTO',
  uncorrected: 'BEFORE · UNCORRECTED',
} as const satisfies Record<BeforeShows, string>;

export const UNITS = {
  density: { after: ' D' },
  percent: { after: '%' },
  degrees: { after: '°' },
  times: { before: '×' },
  pixels: { after: ' px' },
  number: {},
} as const satisfies Record<Unit, { before?: string; after?: string }>;

/** Where each scope's settings are changed, for "set it there" messages. */
export const SCOPES = {
  variant: 'for every frame',
  frame: 'for each frame',
  preferences: 'in Preferences',
} as const satisfies Record<Scope, string>;

/** What a sampled region lies on, as the eyedropper's bar says it. */
export const SURFACES = {
  rebate: 'Rebate',
  image: 'Image area',
  hole: 'Sprocket hole',
  holder: 'Holder',
} as const satisfies Record<Surface, string>;

const text = (control: Control): ControlText => CONTROLS[control];

/** A choice's words; every choice in the catalog has some (checked in the tests). */
export const choiceLabel = (control: Control, choice: string): string | undefined => text(control).choices?.[choice];

export const noteOf = (control: Control, value: ControlValue | undefined): string | undefined =>
  value === undefined ? undefined : text(control).notes?.[String(value)];

const toggleLabel = (control: Control, on: boolean) => text(control).toggle?.[on ? 'on' : 'off'] ?? (on ? 'On' : 'Off');

const valueKey = (value: ControlValue) => (typeof value === 'boolean' ? (value ? 'on' : 'off') : String(value));

export function tipOf(control: Control, value: ControlValue): string | undefined {
  const tip = text(control).tip;
  return typeof tip === 'string' ? tip : tip?.[valueKey(value)];
}

/** A range shows its step's decimals; the step is an f32, so 0.05 may arrive as 0.0500000007. */
const decimals = (step: number) => {
  let d = 0;
  while (d < 6 && Math.abs(Math.round(step * 10 ** d) - step * 10 ** d) > 1e-4) d++;
  return d;
};

type Range = Extract<ControlKind, { type: 'range' }>;

/** A number as a range writes it: "+0.03 D", "0.10%", "−1.5°", "×1.05". Signed when the range is. */
function formatNumber(kind: Range, value: number): string {
  const unit: { before?: string; after?: string } = UNITS[kind.unit];
  const shown = Math.abs(value).toFixed(decimals(kind.step));
  const zero = Number(shown) === 0;
  const sign = kind.min < 0 && !zero ? (value > 0 ? '+' : '−') : '';
  return `${sign}${unit.before ?? ''}${shown}${unit.after ?? ''}`;
}

/** A number typed into a value field: "−0.05", "+2", "0.1%"; null when there is none. */
export function parseNumber(typed: string): number | null {
  const n = Number.parseFloat(typed.replace(/[−–]/g, '-').replace(/[^0-9.+-]/g, ''));
  return Number.isFinite(n) ? n : null;
}

/** Whether a value is the kind's default (a range's within half a step of it). */
export function isDefault(kind: ControlKind, value: ControlValue): boolean {
  if (kind.type === 'range') return typeof value === 'number' && Math.abs(value - kind.default) < kind.step / 2;
  return value === kind.default;
}

/** A control's value in words: "+0.03 D", "Locked", "Linked". */
export function valueText(control: Control, kind: ControlKind, value: ControlValue): string {
  if (kind.type === 'range') return formatNumber(kind, typeof value === 'number' ? value : kind.default);
  if (kind.type === 'toggle') return toggleLabel(control, value === true);
  return choiceLabel(control, String(value)) ?? String(value);
}

export interface ControlOption {
  value: ControlValue;
  label: string;
  /** Shown but not offered: why not. */
  why?: string;
}

/** A choice's or toggle's options, as a segmented control lists them: a toggle's default first. */
export function optionsOf(control: Control, kind: ControlKind): ControlOption[] {
  if (kind.type === 'choice') {
    const unavailable = Object.entries(text(control).unavailable ?? {}).map(([value, u]) => ({ value, ...u }));
    return [...kind.choices.map((c) => ({ value: c, label: choiceLabel(control, c) ?? c })), ...unavailable];
  }
  if (kind.type === 'toggle')
    return [kind.default, !kind.default].map((on) => ({ value: on, label: toggleLabel(control, on) }));
  return [];
}
