// One control as Edit's sidebar and the Preferences sheet show it: what it
// is, its value, and how to change it. A setting's control is built from
// the registry (the catalog's spec and the value the backend read) and the
// label table (domain/controls.ts); changing it sends the backend an `Op`,
// so the rules stay the backend's. A few controls are the view's own (Show
// on frame, Fine-tune): toggles, changed here.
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
  /** A choice's or toggle's options, in order. */
  options: ControlOption[];
  /** Not at its default: shown in the accent. */
  changed: boolean;
  disabled: boolean;
  /** `drag`: a step of a drag after its first, one step to undo with it. */
  change(op: Op, drag?: boolean): void;
}

/** What a panel's row may say about its control, over the label table. */
export type Overrides = Partial<Pick<ControlModel, 'label' | 'short' | 'keys' | 'disabled' | 'all'>>;

/** A setting's control, from its spec and the value the backend read. */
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

/**
 * Whether a setting applies, as the registry declares it: while another of
 * its scope has one of the values it names (a TIFF's compression, the B&W
 * source on B&W). One that doesn't is left out of its panel.
 */
export function applies(spec: ControlSpec, values: Partial<Record<Control, ControlValue>>, specs: Specs): boolean {
  const when = spec.applies;
  if (!when) return true;
  return when.is.includes(String(values[when.control] ?? specs[when.control]?.kind.default));
}

/** The value an op gives a toggle: set, flipped, or back off. */
export function toggled(on: boolean, op: Op): boolean {
  switch (op.type) {
    case 'set':
      return op.value === true;
    case 'nudge':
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

/** One of the view's own controls: Off or On, off by default. */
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

/** The catalog's specs by control. */
export type Specs = Partial<Record<Control, ControlSpec>>;

export const specsByControl = (specs: readonly ControlSpec[]): Specs =>
  Object.fromEntries(specs.map((s) => [s.control, s])) as Specs;
