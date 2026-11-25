// Recipes (FR-ADJ-06): the library is a named list (store/named.ts); each variant keeps its own copy of its recipe.
import type { FrameView } from '../backend/contract.gen';
import { useData } from './data';
import { editName, type NamedKind, type NamedState } from './named';
import type { SliceHost } from './slice';

export interface RecipeActions {
  /** A new recipe of the active frame's own steps, its name ready to be typed over. */
  saveRecipe(): Promise<void>;
  /** The active frame's own steps into the selected recipe. Variants keep their copies. */
  takeFrameSteps(): Promise<void>;
}

export interface RecipeHost extends SliceHost<NamedState> {
  openNamed(kind: NamedKind, select?: number | string): void;
  frame(): FrameView | null;
}

export function recipeActions(host: RecipeHost): RecipeActions {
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
      const l = host.state().named;
      const recipe = l?.kind === 'recipes' ? useData.getState().recipes[l.selected] : undefined;
      const frame = host.frame();
      if (!recipe || !frame) return;
      if (await host.send({ type: 'updateRecipe', recipe: recipe.name, patch: { steps: frame.edit.lab } }))
        host.toast(`“${recipe.name}” takes frame ${frame.index}’s steps — rolls that use it keep theirs`);
    },
  };
}
