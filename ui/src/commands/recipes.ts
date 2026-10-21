// The recipes' commands (FR-ADJ-06): open the library, save a frame's steps
// as a recipe, and move, rename, update and delete in it.
import { useApp } from '../store/app';
import { useData } from '../store/data';
import { IDS } from '../store/dom';
import { defineCommands } from './define';

const s = () => useApp.getState();

/** A scan is open, with a frame on show: its steps can go into a recipe. */
const hasFrame = () => (s().screen === 'scan' || s().screen === 'detail') && !!useData.getState().open;

/** The selected recipe's name field, if it has focus. */
function nameField(): HTMLInputElement | null {
  const el = document.activeElement;
  return el instanceof HTMLInputElement && el.id === IDS.recipeName ? el : null;
}

export const recipeCommands = defineCommands({
  'recipes.open': { title: 'Recipes', run: () => s().openRecipes() },
  'recipes.save': {
    title: 'Save steps as a recipe…',
    enabled: hasFrame,
    run: () => void s().saveRecipe(),
  },
  'recipes.up': { title: 'Previous recipe', run: () => s().moveRecipe(-1) },
  'recipes.down': { title: 'Next recipe', run: () => s().moveRecipe(1) },
  'recipes.enter': { title: 'Edit the recipe’s name', run: () => s().enterRecipe() },
  'recipes.new': { title: 'New recipe from this frame’s steps', enabled: hasFrame, run: () => void s().saveRecipe() },
  'recipes.take': { title: 'Take this frame’s steps', enabled: hasFrame, run: () => void s().takeFrameSteps() },
  'recipes.delete': { title: 'Delete the recipe (asks first)', run: () => void s().deleteRecipe() },
  // Its name field: ↵ keeps the name (leaving the field renames it), Esc puts it back.
  'recipes.nameDone': { title: 'Keep the name', run: () => nameField()?.blur() },
  'recipes.nameRevert': {
    title: 'Put the name back',
    run: () => {
      const field = nameField();
      if (!field) return;
      field.value = field.defaultValue;
      field.blur();
    },
  },
});
