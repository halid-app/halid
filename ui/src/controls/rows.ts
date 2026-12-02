// Edit's sidebar tabs and Preferences are rows: one component draws them, one set of keys drives them.
import type {
  Control,
  ControlSpec,
  ControlValue,
  LabControl,
  NamePreview,
  Op,
  TokenSpec,
} from '../backend/contract.gen';
import type { Keyed } from '../keys/describe';
import { applies, settingControl, type ControlModel, type Overrides, type Specs } from './model';

/** How a note's text reads: the accent for a value set by hand. */
export type NoteTone = 'accent' | 'fg' | 'soft' | 'secondary' | 'tertiary';

export interface RowButton {
  id: string;
  label: string;
  /** Its key, after the label. */
  keys?: string;
  /** What it does, shown as a control's tip is: on hover, and on focus from the keyboard. */
  tip?: string;
  /** It changes every frame of the variant: the ALL tag. */
  all?: boolean;
  run(): void;
}

/** A correction key: its cap, what it does to the picture, and whether it's the user's key rather than the preset's. */
export interface DeckKey {
  cap: string;
  effect: string;
  more: boolean;
  changed: boolean;
}

/** One hand's steps as Edit's Lab tab lays them out, + over −, and the sign that turns them round. */
export interface KeyPanel {
  title: string;
  steps: { k: LabControl; name: string; up: DeckKey; down: DeckKey }[];
  sign: ControlModel | null;
}

export type Row =
  /** A heading: "2 · CLIPPING · APPLIES TO ALL 36 FRAMES"; `all` for what changes every frame. */
  | { type: 'group'; key: string; text: string | Keyed; all: boolean }
  | { type: 'control'; key: string; control: ControlModel }
  /** A sentence across the panel, label column and all: what a panel is for. */
  | { type: 'line'; key: string; text: string | Keyed }
  /** A readout or an explanation; `wrap` for sentences. */
  | { type: 'note'; key: string; label: string; text: string | Keyed; tone: NoteTone; wrap?: boolean }
  | { type: 'buttons'; key: string; buttons: RowButton[] }
  /** The correction keys, TONE and COLOUR (Preferences, the welcome). */
  | { type: 'keys'; key: string; panels: KeyPanel[] }
  /** The file name template's field, its tokens and what it gives the frame on show (TemplateField). */
  | {
      type: 'template';
      key: string;
      label: string;
      tip?: string;
      value: string;
      preview: NamePreview | null;
      tokens: TokenSpec[];
    }
  /** A path, cut in the middle when long, whole in its tooltip; and what's wrong with it. */
  | { type: 'path'; key: string; label: string; path: string; warning?: string };

export const group = (text: string | Keyed, all = false): Row => ({
  type: 'group',
  key: `g:${typeof text === 'string' ? text : text.map((p) => (typeof p === 'string' ? p : p.key)).join('')}`,
  text,
  all,
});

export const controlRow = (control: ControlModel): Row => ({ type: 'control', key: control.id, control });

/** None when the catalog hasn't the setting or it doesn't apply; `over` goes on the panel's `defaults`. */
export const settingRows =
  (
    specs: Specs,
    valuesOf: (spec: ControlSpec) => Partial<Record<Control, ControlValue>>,
    change: (control: Control, op: Op, drag?: boolean) => void,
    defaults: Overrides = {},
  ) =>
  (control: Control, over: Overrides = {}): Row[] => {
    const spec = specs[control];
    if (!spec) return [];
    const values = valuesOf(spec);
    if (!applies(spec, values, specs)) return [];
    const set = (op: Op, drag?: boolean) => change(control, op, drag);
    return [controlRow(settingControl(spec, values[control], set, { ...defaults, ...over }))];
  };

export const note = (key: string, label: string, text: string | Keyed, tone: NoteTone = 'fg', wrap = false): Row => ({
  type: 'note',
  key,
  label,
  text,
  tone,
  wrap,
});

export const controlsIn = (rows: readonly Row[]): ControlModel[] =>
  rows.flatMap((r) => (r.type === 'control' ? [r.control] : []));

/** The controls a tab's list of changes names: those with a short name, off their default. */
export const changedIn = (rows: readonly Row[]) => controlsIn(rows).filter((c) => c.short !== undefined && c.changed);

/** `TabDiff`: "LV Locked  BK +0.03"; empty when nothing has changed. */
export const diffText = (rows: readonly Row[]) =>
  changedIn(rows)
    .map((c) => (c.short ? `${c.short} ${c.text}` : c.text))
    .join('  ');
