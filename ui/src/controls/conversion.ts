// The roll page's Conversion section (FR-LIB-13) as rows: the selected
// variant's own settings, from the registry: process, the B&W source with
// a line on what it does, where auto levels come from, and its recipe
// (FR-ADJ-06). An offline scan's are in its folder, out of reach.
import type { Control, ControlValue, Op, Recipe, StepConvention, VariantView } from '../backend/contract.gen';
import { noteOf } from '../domain/controls';
import { copyState, recipeSteps } from '../domain/recipes';
import { applies, settingControl, type ControlModel, type Specs } from './model';
import { controlRow, group, note, type Row } from './rows';

/** The recipes to choose from, and choosing one. */
export interface RecipeInput {
  recipes: readonly Recipe[];
  convention: Pick<StepConvention, 'invertDensity' | 'invertColor'>;
  set(recipe: string | null): void;
}

/** A choice's value after an op: set, nudged round the options, or back to the first. */
function chosen(values: readonly string[], value: string, op: Op): string {
  switch (op.type) {
    case 'set':
      return String(op.value);
    case 'nudge': {
      const by = op.direction === 'increase' ? 1 : -1;
      const at = Math.max(0, values.indexOf(value));
      return values[(at + by + values.length) % values.length];
    }
    case 'reset':
      return values[0];
  }
}

/**
 * The variant's recipe: None or one of the library's, and its copy when
 * the library no longer has it. Choosing one copies it into the variant;
 * choosing the same again takes the library's steps as they are now.
 */
function recipeRows(view: VariantView, input: RecipeInput): Row[] {
  const copy = view.recipe ?? null;
  if (!copy && !input.recipes.length) return [];
  const state = copy ? copyState(copy, input.recipes) : 'same';
  const names = [...(copy && state === 'gone' ? [copy.name] : []), ...input.recipes.map((r) => r.name)];
  const options = [{ value: '', label: 'None' }, ...names.map((n) => ({ value: n, label: n }))];
  const value = copy?.name ?? '';
  const control: ControlModel = {
    id: 'recipe',
    label: 'Recipe',
    tip: 'Standing Lab steps under every frame’s own: each frame still reads step 0. The variant keeps a copy.',
    all: false,
    kind: { type: 'choice', choices: options.map((o) => o.value), default: '' },
    value,
    text: copy?.name ?? 'None',
    options,
    changed: !!copy,
    disabled: false,
    change: (op) => {
      const to = chosen(
        options.map((o) => o.value),
        value,
        op,
      );
      // The copy the library no longer has can't be chosen again.
      if (to === value && state === 'gone') return;
      input.set(to || null);
    },
  };
  const how = {
    same: '',
    changed: ' · the library’s has changed since: choose it again for its steps now',
    gone: ' · kept: the library no longer has it',
  }[state];
  return [
    controlRow(control),
    ...(copy
      ? [note('recipeSteps', '', `${recipeSteps(copy, view.meta.filmType, input.convention)}${how}`, 'tertiary', true)]
      : []),
  ];
}

const heading = (frames: number) => group(`CONVERSION · APPLIES TO ALL ${frames} FRAMES`, true);

export function conversionRows(
  specs: Specs,
  view: VariantView,
  frames: number,
  change: (control: Control, op: Op) => void,
  recipes: RecipeInput,
): Row[] {
  const setting = (control: Control): Row[] => {
    const spec = specs[control];
    // The heading says they change every frame: no ALL tag on each.
    return spec && applies(spec, view.controls, specs)
      ? [controlRow(settingControl(spec, view.controls[control], (op) => change(control, op), { all: false }))]
      : [];
  };
  const explained = (control: Control, value: ControlValue | undefined): Row[] => {
    const text = noteOf(control, value);
    return text ? [note(`${control}Note`, '', text, 'tertiary', true)] : [];
  };
  // The B&W source applies on B&W only (the registry says so), with a line on what it does.
  const bwSource = setting('bwSource');
  return [
    heading(frames),
    ...setting('process'),
    ...(bwSource.length ? [...bwSource, ...explained('bwSource', view.controls.bwSource)] : []),
    ...setting('levelsFrom'),
    ...recipeRows(view, recipes),
  ];
}

/** An offline scan's variant (FR-LIB-11): its settings are kept in its folder. */
export function offlineConversionRows(frames: number): Row[] {
  return [
    heading(frames),
    note(
      'conversionOffline',
      '',
      'Kept in the scan’s folder — connect its drive to see and change them.',
      'tertiary',
      true,
    ),
  ];
}
