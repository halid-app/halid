// What the UI says about scan setups and their flat-fields (FR-LENS-02,
// -03): the library's rows and badges, a flat's problems, and the
// confirmations. The rules are the backend's.
import type { FlatState, FlatWarning, ScanSetup, SetupChange, SetupView } from '../backend/contract.gen';
import { showDay } from './dates';

/** A flat-field's badge: FLAT · OK, … */
export type FlatStatus = 'OK' | 'CLIPPED' | 'UNDEREXPOSED' | 'MISSING' | 'NONE';

/** The flat-field files as the backend checked them, by path. */
export type Flats = Readonly<Record<string, FlatState>>;

/** A setup's flat-field as a badge; OK while it's being checked. */
export function flatStatus(flat: string | null | undefined, flats: Flats): FlatStatus {
  if (!flat) return 'NONE';
  const state = flats[flat];
  if (state?.type === 'missing') return 'MISSING';
  return state?.type === 'warned' ? warnedStatus(state.warnings) : 'OK';
}

/** Warnings as a badge: exposure first. */
export function warnedStatus(warnings: readonly FlatWarning[]): FlatStatus {
  if (warnings.some((w) => w.type === 'clipped')) return 'CLIPPED';
  if (warnings.some((w) => w.type === 'underexposed')) return 'UNDEREXPOSED';
  return 'OK';
}

const percent = (v: number) => `${(v * 100).toFixed(v < 0.1 ? 1 : 0)}%`;
const shape = ([w, h]: [number, number]) => (w >= h ? 'landscape' : 'portrait');

/** What is wrong with a flat-field, a sentence each. */
const WORDS: { [T in FlatWarning['type']]: (w: Extract<FlatWarning, { type: T }>) => string } = {
  clipped: (w) => `Clipped — ${percent(w.fraction)} of pixels at full scale. Dim the light or shorten the exposure.`,
  underexposed: (w) =>
    `Underexposed — the brightest channel reaches ${percent(w.brightest)} of full scale; aim for 60–80%.`,
  cameraMismatch: (w) => `Another camera — the flat is from the ${w.flat}, the scans from the ${w.roll}.`,
  orientationMismatch: (w) =>
    `Different orientation from the scans — the flat is ${shape(w.flat)}, the scans are ${shape(w.roll)}.`,
  sizeMismatch: (w) => `Different size from the scans — ${w.flat.join('×')} against ${w.roll.join('×')}.`,
};

export const flatWarningText = (w: FlatWarning) => (WORDS[w.type] as (w: FlatWarning) => string)(w);

/** A setup's flat-field problems, as the library lists them. */
export function flatProblems(status: FlatStatus, flat: string | null, flats: Flats): string[] {
  if (status === 'NONE') return ['No flat-field — lens and light falloff stay in every scan made with this setup.'];
  if (status === 'MISSING') return ['The flat-field file is missing.'];
  const state = flat ? flats[flat] : undefined;
  return state?.type === 'warned' ? state.warnings.map(flatWarningText) : [];
}

/** A file checked as a setup's new flat: what's wrong, or what's right. */
export function candidateLines(warnings: readonly FlatWarning[], peak: number, camera: string | null): string[] {
  if (warnings.length) return warnings.map(flatWarningText);
  return [
    `Exposure ${percent(peak)} of full scale`,
    camera ? `Same camera (${camera}), size and orientation as the scans` : 'No scans to compare it with yet',
  ];
}

/** "1.0×"; empty without one. */
export const magnificationText = (m: number | null) => (m ? `${m.toFixed(1)}×` : '');

/** "+0.004", "−0.002". */
export const k1Text = (k1: number) => `${k1 >= 0 ? '+' : '−'}${Math.abs(k1).toFixed(3)}`;

/** A typed number, a minus sign (−) as a hyphen, a trailing × ignored; null when it isn't one. */
export function parseNumber(text: string): number | null {
  const v = Number(text.replace('−', '-').replace(/×\s*$/, '').trim());
  return text.trim() && Number.isFinite(v) ? v : null;
}

/** Whether a setup's captures are mirror images of the film (FR-GEO-03). */
export const MIRRORED_OPTIONS = [
  { value: 'no', label: 'No' },
  { value: 'yes', label: 'Yes' },
] as const;

/** When a setup is mirrored, and what it does. */
export const MIRRORED_HINT = 'Emulsion side to the camera: frames are flipped back';

/** "Nikkor 60mm f/2.8 Micro · 1.0× · k1 +0.004", and "· mirrored" when it is. */
export const setupSub = (s: ScanSetup) =>
  [
    s.lens || 'no lens set',
    magnificationText(s.magnification) || 'no magnification',
    `k1 ${k1Text(s.k1)}`,
    ...(s.mirrored ? ['mirrored'] : []),
  ].join(' · ');

/** "12 scans · last used 28 Sep 2026". */
export const usageText = (v: SetupView) =>
  `${v.scans} scan${v.scans === 1 ? '' : 's'} · last used ${v.lastUsed ? showDay(v.lastUsed) : 'never'}`;

/** The armed delete: "Delete — 12 scans keep their copy". */
export const deleteText = (scans: number) =>
  `Delete — ${scans} scan${scans === 1 ? ' keeps its' : 's keep their'} copy`;

/** The import's setup list: the name, and its flat when that isn't OK. */
export const setupOption = (s: SetupView, flats: Flats) => {
  const status = flatStatus(s.flatField, flats);
  return status === 'OK' ? s.name : `${s.name} · flat ${status.toLowerCase()}`;
};

export const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;

/** How a setup edited since renders a scan differently, a sentence each (FR-LENS-02). */
const CHANGES: { [T in SetupChange['type']]: (c: Extract<SetupChange, { type: T }>) => string } = {
  mirrored: (c) =>
    c.now
      ? 'Now mirrored: the film faced the camera emulsion side, so every frame is flipped back.'
      : 'No longer mirrored: frames come out as shot.',
  flatField: (c) => (c.now ? `A new flat-field: ${fileName(c.now)}.` : 'No flat-field now.'),
  distortion: () => 'Another lens distortion.',
};

export const setupChangeText = (c: SetupChange) => (CHANGES[c.type] as (c: SetupChange) => string)(c);

/**
 * How a scan's copy of its setup stands against the library (FR-LENS-02):
 * the same, edited there since in what it renders with (the flat-field, k1
 * and mirror, as the core compares them), or no longer there.
 */
export function setupCopyState(copy: ScanSetup, setups: readonly SetupView[]): 'same' | 'changed' | 'gone' {
  const there = setups.find((s) => s.id === copy.id);
  if (!there) return 'gone';
  const same = there.flatField === copy.flatField && there.k1 === copy.k1 && there.mirrored === copy.mirrored;
  return same ? 'same' : 'changed';
}
