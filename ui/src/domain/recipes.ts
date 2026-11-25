// Recipes (FR-ADJ-06) as the UI words them; the rules are the backend's.
import type { FilmType, Recipe, StepConvention, Stock } from '../backend/contract.gen';
import { correctionsText, readSteps, STEP_KEYS } from './steps';

export interface Recipes {
  recipes: readonly Recipe[];
  recipeByStock: Partial<Record<string, string>>;
}

type Convention = Pick<StepConvention, 'invertDensity' | 'invertColor'>;

/** A recipe's steps as the user reads them: "D+1 M−2 K+3", or "No steps". */
export function recipeSteps(recipe: Recipe, film: FilmType, convention: Convention): string {
  return correctionsText(film, readSteps(convention, recipe.steps)) || 'No steps';
}

/** The recipe last used with a stock, while the library has it: what an import of it starts with. */
export function stockRecipe(stock: Stock | null | undefined, r: Recipes): string | null {
  const name = stock ? r.recipeByStock[stock.id] : undefined;
  return name && r.recipes.some((x) => x.name === name) ? name : null;
}

/** "Last used with Portra 400 and Ektar 100", by the stocks' names; "" when none. */
export function lastUsedText(name: string, r: Recipes, stockName: (id: string) => string): string {
  const stocks = Object.entries(r.recipeByStock)
    .filter(([, used]) => used === name)
    .map(([id]) => stockName(id));
  if (!stocks.length) return '';
  const list = stocks.length > 1 ? `${stocks.slice(0, -1).join(', ')} and ${stocks[stocks.length - 1]}` : stocks[0];
  return `Last used with ${list}`;
}

/** How a variant's copy stands against the library's; either way it renders with its own. */
export function copyState(copy: Recipe, recipes: readonly Recipe[]): 'same' | 'changed' | 'gone' {
  const there = recipes.find((r) => r.name === copy.name);
  if (!there) return 'gone';
  return STEP_KEYS.every((k) => there.steps[k] === copy.steps[k]) ? 'same' : 'changed';
}
