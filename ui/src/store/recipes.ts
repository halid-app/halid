// The recipe library (FR-ADJ-06), a slice of the app store: the dialog's
// selected recipe and a delete waiting for its confirmation; saving the
// active frame's steps as a recipe, and taking them into one. The rules
// are the backend's: each variant keeps its own copy of its recipe.
import type { FrameView, Recipe, Reply, Request } from '../backend/contract.gen';
import { IDS } from './dom';
import { useData } from './data';
import type { Messages } from './messages';

export interface RecipeLibrary {
  /** The selected recipe, by its place in the list: a rename keeps it. */
  selected: number;
  /** The recipe whose delete is waiting for a second press. */
  armed: string | null;
}

export interface RecipeState {
  recipeLib: RecipeLibrary | null;
}

export const initialRecipes = (): RecipeState => ({ recipeLib: null });

export interface RecipeActions {
  openRecipes(select?: number): void;
  selectRecipe(at: number): void;
  /** ↑ ↓: the recipe above or below. */
  moveRecipe(by: number): void;
  /** ↵: edit its name. */
  enterRecipe(): void;
  /**
   * Save steps as a recipe… (FR-ADJ-06): the active frame's own steps, a
   * new recipe whose name is ready to be typed over.
   */
  saveRecipe(): Promise<void>;
  /** The selected recipe's name, when its field is left. */
  renameRecipe(name: string): Promise<void>;
  /** The active frame's own steps into the selected recipe. Variants keep their copies. */
  takeFrameSteps(): Promise<void>;
  /** Delete: the first press asks, the second deletes. */
  deleteRecipe(): Promise<void>;
}

export interface RecipeHost {
  state(): RecipeState;
  set(p: Partial<RecipeState> & { overlay?: 'recipes' }): void;
  send(command: Request, messages?: Messages): Promise<Reply | null>;
  toast(msg: string): void;
  /** The open scan's active frame, if a scan is open. */
  frame(): FrameView | null;
}

const recipes = (): readonly Recipe[] => useData.getState().recipes;

/** Within the list, or 0. */
const clamp = (at: number) => Math.max(0, Math.min(recipes().length - 1, at));

/** The name field, ready to be typed over. */
function editName() {
  setTimeout(() => {
    const el = document.getElementById(IDS.recipeName);
    if (el instanceof HTMLInputElement) {
      el.focus();
      el.select();
    }
  }, 0);
}

export function recipeActions(host: RecipeHost): RecipeActions {
  const lib = () => host.state().recipeLib;
  const patchLib = (p: Partial<RecipeLibrary>) => {
    const l = lib();
    if (l) host.set({ recipeLib: { ...l, ...p } });
  };
  const selected = () => {
    const l = lib();
    return l ? recipes()[l.selected] : undefined;
  };

  return {
    openRecipes(select = 0) {
      host.set({ overlay: 'recipes', recipeLib: { selected: clamp(select), armed: null } });
    },
    selectRecipe(at) {
      patchLib({ selected: clamp(at), armed: null });
    },
    moveRecipe(by) {
      const l = lib();
      if (l) patchLib({ selected: clamp(l.selected + by), armed: null });
    },
    enterRecipe() {
      if (selected()) editName();
    },
    async saveRecipe() {
      const frame = host.frame();
      if (!frame) return;
      const r = await host.send({ type: 'createRecipe', name: 'New recipe', steps: frame.edit.lab });
      if (r?.type !== 'recipe') return;
      host.set({
        overlay: 'recipes',
        recipeLib: { selected: clamp(recipes().findIndex((x) => x.name === r.recipe.name)), armed: null },
      });
      editName();
    },
    async renameRecipe(name) {
      const recipe = selected();
      if (!recipe || name === recipe.name) return;
      await host.send({ type: 'updateRecipe', recipe: recipe.name, patch: { name } });
    },
    async takeFrameSteps() {
      const recipe = selected();
      const frame = host.frame();
      if (!recipe || !frame) return;
      if (await host.send({ type: 'updateRecipe', recipe: recipe.name, patch: { steps: frame.edit.lab } }))
        host.toast(`“${recipe.name}” takes frame ${frame.index}’s steps — rolls that use it keep theirs`);
    },
    async deleteRecipe() {
      const l = lib();
      const recipe = selected();
      if (!l || !recipe) return;
      if (l.armed !== recipe.name) return patchLib({ armed: recipe.name });
      if (!(await host.send({ type: 'deleteRecipe', recipe: recipe.name }))) return;
      patchLib({ selected: clamp(l.selected), armed: null });
      host.toast(`Deleted “${recipe.name}” — rolls that use it keep their own copy`);
    },
  };
}
