// The recipes' commands (FR-ADJ-06).
import { useApp } from '../store/app';
import { useData } from '../store/data';
import { defineCommands } from './define';

const s = () => useApp.getState();

/** A scan is open, with a frame on show: its steps can go into a recipe. */
const hasFrame = () => (s().screen === 'scan' || s().screen === 'detail') && !!useData.getState().open;

export const recipeCommands = defineCommands({
  'recipes.open': { title: 'Recipes', run: () => s().openNamed('recipes') },
  'recipes.save': {
    title: 'Save steps as a recipe…',
    enabled: hasFrame,
    run: () => void s().saveRecipe(),
  },
  'recipes.new': { title: 'New recipe from this frame’s steps', enabled: hasFrame, run: () => void s().saveRecipe() },
  'recipes.choose': {
    title: 'Choose the recipe for the variant on show',
    enabled: () => !!s().named,
    run: () => void s().chooseSelectedRecipe(),
  },
  'recipes.take': { title: 'Take this frame’s steps', enabled: hasFrame, run: () => void s().takeFrameSteps() },
});
