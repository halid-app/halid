// Recipes (FR-ADJ-06), a slice of the app store: saving the active frame's
// steps as a recipe, giving one a frame's steps, and choosing the open
// variant's (Edit's Lab tab). The library itself is a named list
// (store/named.ts); the rules are the backend's, and each variant keeps its
// own copy of its recipe.
import type { FrameView } from '../backend/contract.gen';
import { useData } from './data';
import { editName, type NamedKind, type NamedState } from './named';
import type { SliceHost } from './slice';

export interface RecipeActions {
  /**
   * Save steps as a recipe… (FR-ADJ-06): the active frame's own steps, a
   * new recipe whose name is ready to be typed over.
   */
  saveRecipe(): Promise<void>;
  /** The active frame's own steps into the selected recipe. Variants keep their copies. */
  takeFrameSteps(): Promise<void>;
  /** A copy of a recipe into the open variant, or none: every frame renders again and keeps its state. */
  setVariantRecipe(recipe: string | null): Promise<void>;
}

export interface RecipeHost extends SliceHost<NamedState> {
  openNamed(kind: NamedKind, select?: number | string): void;
  /** The open scan's active frame, if a scan is open. */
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
    async setVariantRecipe(recipe) {
      const open = useData.getState().open;
      if (open)
        await host.send({ type: 'setVariantRecipe', scan: open.scan.id, variant: open.variant.meta.id, recipe });
    },
  };
}
