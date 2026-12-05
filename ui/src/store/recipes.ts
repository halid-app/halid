// Recipes (FR-ADJ-06): the library is a named list (store/named.ts); each variant keeps its own copy of its recipe.
import type { FrameView, Pick as VariantRef } from '../backend/contract.gen';
import { useData } from './data';
import { editName, type NamedKind, type NamedState } from './named';
import type { OverlayHost } from './overlays';
import type { SliceHost } from './slice';

export interface RecipeActions {
  /** A new recipe of the active frame's own steps, its name ready to be typed over. */
  saveRecipe(): Promise<void>;
  /** The active frame's own steps into the selected recipe. Variants keep their copies. */
  takeFrameSteps(): Promise<void>;
  /** The selected recipe onto the variant on show, as the roll page's Recipe choice does. */
  chooseSelectedRecipe(): Promise<void>;
}

export interface RecipeHost extends SliceHost<NamedState>, Pick<OverlayHost<'recipes', never>, 'close'> {
  openNamed(kind: NamedKind, select?: number | string): void;
  frame(): FrameView | null;
  /** The variant on show, and what it's called. */
  onShow(): { ref: VariantRef; name: string } | null;
}

export function recipeActions(host: RecipeHost): RecipeActions {
  const selected = () => {
    const l = host.state().named;
    return l?.kind === 'recipes' ? useData.getState().recipes[l.selected] : undefined;
  };
  return {
    async saveRecipe() {
      const frame = host.frame();
      if (!frame) return;
      const r = await host.send({ type: 'createRecipe', name: 'New recipe', steps: frame.edit.lab });
      if (r?.type !== 'recipe') return;
      host.openNamed('recipes', r.recipe.name);
      editName();
    },
    async takeFrameSteps() {
      const recipe = selected();
      const frame = host.frame();
      if (!recipe || !frame) return;
      if (await host.send({ type: 'updateRecipe', recipe: recipe.name, patch: { steps: frame.edit.lab } }))
        host.toast(`“${recipe.name}” takes frame ${frame.index}’s steps — rolls that use it keep theirs`);
    },
    async chooseSelectedRecipe() {
      const recipe = selected();
      if (!recipe) return;
      const on = host.onShow();
      if (!on) return host.toast('Open a roll to use a recipe: in Review, Edit or on its roll page');
      if (!(await host.send({ type: 'setVariantRecipe', ...on.ref, recipe: recipe.name }))) return;
      host.close();
      host.toast(`${on.name} uses “${recipe.name}” now`);
    },
  };
}
