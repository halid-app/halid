// The roll page's controls: its Conversion section as rows (FR-LIB-13, FR-ADJ-06), and its format.
import type { Control, ControlValue, Format, Op, Recipe, StepConvention, VariantView } from '../backend/contract.gen';
import { noteOf } from '../domain/controls';
import { copyState, recipeSteps } from '../domain/recipes';
import { viewChoice, type ControlModel, type Specs } from './model';
import { controlRow, group, note, settingRows, type Row } from './rows';

export interface RecipeInput {
  recipes: readonly Recipe[];
  convention: Pick<StepConvention, 'invertDensity' | 'invertColor'>;
  set(recipe: string | null): void;
}

/** Choosing one copies it into the variant; the same again takes the library's steps as they are now. */
function recipeRows(view: VariantView, input: RecipeInput): Row[] {
  const copy = view.recipe ?? null;
  if (!copy && !input.recipes.length) return [];
  const state = copy ? copyState(copy, input.recipes) : 'same';
  const names = [...(copy && state === 'gone' ? [copy.name] : []), ...input.recipes.map((r) => r.name)];
  const options = [{ value: '', label: 'None' }, ...names.map((n) => ({ value: n, label: n }))];
  const value = copy?.name ?? '';
  const words = {
    label: 'Recipe',
    tip: 'Standing Lab steps under every frame’s own: each frame still reads step 0. The variant keeps a copy.',
  };
  const control = viewChoice('recipe', words, options, value, (to) => {
    // The copy the library no longer has can't be chosen again.
    if (to === value && state === 'gone') return;
    input.set(to || null);
  });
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

/** Names the variant it changes: "CONVERSION · SCAN 2 · WARM · ALL 36 FRAMES". */
const heading = (variant: string, frames: number) =>
  group(`CONVERSION · ${variant.toUpperCase()} · ALL ${frames} FRAMES`, true);

export function conversionRows(
  specs: Specs,
  view: VariantView,
  variant: string,
  frames: number,
  change: (control: Control, op: Op) => void,
  recipes: RecipeInput,
): Row[] {
  // The heading says they change every frame: no ALL tag on each.
  const setting = settingRows(specs, () => view.controls, change, { all: false });
  const explained = (control: Control, value: ControlValue | undefined): Row[] => {
    const text = noteOf(control, value);
    return text ? [note(`${control}Note`, '', text, 'tertiary', true)] : [];
  };
  // On B&W only, as the registry says.
  const bwSource = setting('bwSource');
  return [
    heading(variant, frames),
    ...setting('process'),
    ...(bwSource.length ? [...bwSource, ...explained('bwSource', view.controls.bwSource)] : []),
    ...setting('levelsFrom'),
    ...recipeRows(view, recipes),
  ];
}

/** One Tab stop, ↑↓ through the formats (FR-LIB-04); there's no default to go back to. */
export function formatControl(
  options: { value: Format & string; label: string }[],
  format: Format,
  set: (format: Format) => void,
): ControlModel {
  const value = typeof format === 'string' ? format : '';
  const model = viewChoice('rollFormat', { label: 'Format' }, options, value, (to) => {
    const next = options.find((o) => o.value === to);
    if (next && to !== value) set(next.value);
  });
  return {
    ...model,
    change: (op) => {
      if (op.type !== 'reset') model.change(op);
    },
  };
}

export function offlineConversionRows(variant: string, frames: number): Row[] {
  return [
    heading(variant, frames),
    note(
      'conversionOffline',
      '',
      'Kept in the scan’s folder — connect its drive to see and change them.',
      'tertiary',
      true,
    ),
  ];
}
