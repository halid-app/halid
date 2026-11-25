// The roll page's Conversion section as rows (FR-LIB-13, FR-ADJ-06).
import type { Control, ControlValue, Op, Recipe, StepConvention, VariantView } from '../backend/contract.gen';
import { noteOf } from '../domain/controls';
import { copyState, recipeSteps } from '../domain/recipes';
import { viewChoice, type Specs } from './model';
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

const heading = (frames: number) => group(`CONVERSION · APPLIES TO ALL ${frames} FRAMES`, true);

export function conversionRows(
  specs: Specs,
  view: VariantView,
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
    heading(frames),
    ...setting('process'),
    ...(bwSource.length ? [...bwSource, ...explained('bwSource', view.controls.bwSource)] : []),
    ...setting('levelsFrom'),
    ...recipeRows(view, recipes),
  ];
}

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
