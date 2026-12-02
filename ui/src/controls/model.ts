// One control as Edit's sidebar and Preferences show it: a setting's change is an `Op`, so the rules stay the backend's.
import type { Control, ControlKind, ControlSpec, ControlValue, Op } from '../backend/contract.gen';
import { CONTROLS, isDefault, optionsOf, tipOf, valueText, type ControlOption } from '../domain/controls';

export interface ControlModel {
  /** Unique in its panel: the setting's control, or the view's own name. */
  id: string;
  label: string;
  /** Keys that do the same, after the label: "Rotate  [ ]". */
  keys?: string;
  /** In the tab row's list of changes: see `ControlText.short`. */
  short?: string;
  tip?: string;
  /** Changes every frame of the variant: tagged ALL. */
  all: boolean;
  kind: ControlKind;
  value: ControlValue;
  /** The value in words: "+0.03 D", "Locked". */
  text: string;
  options: ControlOption[];
  /** Not at its default: shown in the accent. */
  changed: boolean;
  disabled: boolean;
  /** `drag`: a step of a drag after its first, one step to undo with it. */
  change(op: Op, drag?: boolean): void;
}

/** What a panel's row may say about its control, over the label table. */
export type Overrides = Partial<Pick<ControlModel, 'label' | 'short' | 'keys' | 'disabled' | 'all'>>;

export function settingControl(
  spec: ControlSpec,
  value: ControlValue | undefined,
  change: (op: Op, drag?: boolean) => void,
  over: Overrides = {},
): ControlModel {
  const { control, kind } = spec;
  const v = value ?? kind.default;
  const text = CONTROLS[control];
  return {
    id: control,
    label: text.label,
    short: 'short' in text ? text.short : undefined,
    tip: tipOf(control, v),
    all: spec.scope === 'variant',
    kind,
    value: v,
    text: valueText(control, kind, v),
    options: optionsOf(control, kind),
    changed: !isDefault(kind, v),
    disabled: false,
    change,
    ...over,
  };
}

/** One that doesn't apply is left out of its panel (a TIFF's compression, the B&W source on B&W). */
export function applies(spec: ControlSpec, values: Partial<Record<Control, ControlValue>>, specs: Specs): boolean {
  const when = spec.applies;
  if (!when) return true;
  return when.is.includes(String(values[when.control] ?? specs[when.control]?.kind.default));
}

/** Off by default: ↑ turns it on and ↓ off, as the backend steps a toggle; a cycle flips it. */
function toggled(on: boolean, op: Op): boolean {
  switch (op.type) {
    case 'set':
      return op.value === true;
    case 'nudge':
      return op.direction === 'increase';
    case 'cycle':
      return !on;
    case 'reset':
      return false;
  }
}

interface ViewToggleText {
  label: string;
  keys?: string;
  short?: string;
  tip?: string;
}

const OFF_ON = { type: 'toggle', default: false } as const satisfies ControlKind;

export function viewToggle(id: string, words: ViewToggleText, on: boolean, set: (on: boolean) => void): ControlModel {
  return {
    id,
    ...words,
    all: false,
    kind: OFF_ON,
    value: on,
    text: on ? 'On' : 'Off',
    options: [
      { value: false, label: 'Off' },
      { value: true, label: 'On' },
    ],
    changed: on,
    disabled: false,
    change: (op) => set(toggled(on, op)),
  };
}

/** As the backend moves a choice: a nudge stops at the ends, a cycle goes round. */
function chosen(values: readonly string[], value: string, op: Op): string {
  switch (op.type) {
    case 'set':
      return String(op.value);
    case 'nudge':
    case 'cycle': {
      const to = Math.max(0, values.indexOf(value)) + (op.direction === 'increase' ? 1 : -1);
      const n = values.length;
      return values[op.type === 'cycle' ? (to + n) % n : Math.min(n - 1, Math.max(0, to))];
    }
    case 'reset':
      return values[0];
  }
}

/** The first option, `''`, is none; `set` gets the one already chosen too. */
export function viewChoice(
  id: string,
  words: ViewToggleText,
  options: { value: string; label: string }[],
  value: string,
  set: (value: string) => void,
): ControlModel {
  const values = options.map((o) => o.value);
  return {
    id,
    ...words,
    all: false,
    kind: { type: 'choice', choices: values, default: values[0] },
    value,
    text: options.find((o) => o.value === value)?.label ?? value,
    options,
    changed: value !== values[0],
    disabled: false,
    change: (op) => set(chosen(values, value, op)),
  };
}

export type Specs = Partial<Record<Control, ControlSpec>>;

export const specsByControl = (specs: readonly ControlSpec[]): Specs =>
  Object.fromEntries(specs.map((s) => [s.control, s])) as Specs;
