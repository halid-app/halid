// A variant's recipe (FR-ADJ-06) as rows: chosen in Edit's Lab tab, shown
// on the roll page. The variant keeps a copy, so the rows say how it stands
// against the library's.
import type { Recipe, StepConvention, VariantView } from '../backend/contract.gen';
import { copyState, recipeSteps } from '../domain/recipes';
import { viewChoice } from './model';
import { controlRow, note, type Row } from './rows';

/** The recipes to choose from, and how the steps read. */
export interface RecipesInput {
  list: readonly Recipe[];
  convention: Pick<StepConvention, 'invertDensity' | 'invertColor'>;
}

const WORDS = {
  label: 'Recipe',
  tip: 'Standing Lab steps under every frame’s own: each frame still reads step 0. The variant keeps a copy.',
};

/** The copy's steps, and how it stands against the library's: `again`, where choosing it again takes the library's. */
function stepsRow(view: VariantView, input: RecipesInput, state: ReturnType<typeof copyState>, again: string): Row[] {
  const copy = view.recipe;
  if (!copy) return [];
  const how = {
    same: '',
    changed: ` · the library’s has changed since: choose it again${again} for its steps now`,
    gone: ' · kept: the library no longer has it',
  }[state];
  return [
    note('recipeSteps', '', `${recipeSteps(copy, view.meta.filmType, input.convention)}${how}`, 'tertiary', true),
  ];
}

/**
 * The variant's recipe to choose: None or one of the library's, and its
 * copy when the library no longer has it. Choosing one copies it into the
 * variant; choosing the same again takes the library's steps as they are now.
 */
export function recipeChoiceRows(view: VariantView, input: RecipesInput, set: (recipe: string | null) => void): Row[] {
  const copy = view.recipe ?? null;
  // Nothing to choose yet: Save as recipe… makes the first.
  if (!copy && !input.list.length) return [note('recipe', WORDS.label, 'None')];
  const state = copy ? copyState(copy, input.list) : 'same';
  const names = [...(copy && state === 'gone' ? [copy.name] : []), ...input.list.map((r) => r.name)];
  const options = [{ value: '', label: 'None' }, ...names.map((n) => ({ value: n, label: n }))];
  const value = copy?.name ?? '';
  const control = viewChoice('recipe', WORDS, options, value, (to) => {
    // The copy the library no longer has can't be chosen again.
    if (to === value && state === 'gone') return;
    set(to || null);
  });
  return [controlRow(control), ...stepsRow(view, input, state, '')];
}

/** The variant's recipe as it is, to read: its name, or None, and its steps. */
export function recipeShownRows(view: VariantView, input: RecipesInput): Row[] {
  const copy = view.recipe ?? null;
  if (!copy && !input.list.length) return [];
  const state = copy ? copyState(copy, input.list) : 'same';
  return [note('recipe', WORDS.label, copy?.name ?? 'None'), ...stepsRow(view, input, state, ' in Edit')];
}
