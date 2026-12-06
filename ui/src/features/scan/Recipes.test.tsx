// Recipes (FR-ADJ-06) on the rendered app and the mock.
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { backend } from '../../backend';
import type { LabCorrection } from '../../backend/contract.gen';
import { createMockBackend } from '../../backend/mock';
import { runCommand } from '../../commands';
import { startSession } from '../../store/session';
import { d, frame, openEdit, press, s, settle, variant } from '../../test/edit';

const LED: LabCorrection = { d: 1, c: 0, m: -2, y: 0, k: 3, s: 0 };
const TUNGSTEN = { ...LED, y: -4 };

/** A fresh start with LED panel, and Tungsten too, in the recipe library. */
async function withRecipes(tungsten = false) {
  const recipes = [{ name: 'LED panel', steps: LED }, ...(tungsten ? [{ name: 'Tungsten', steps: TUNGSTEN }] : [])];
  await startSession(() => createMockBackend({ recipes }));
}

/** The CineStill roll's first scan and its variant, as the roll page selects them. */
const cs = () => {
  const scan = d().rolls.cs.scans[0];
  return { scan: scan.id, variant: scan.summary!.variants[0].id };
};

const badge = () => document.querySelector('[data-part="recipe"]')?.textContent ?? null;
const dialog = () => document.querySelector('[data-component="RecipeLibrary"]');

describe('recipes', () => {
  it('Save steps as a recipe… keeps the frame’s own steps, named to type over', async () => {
    await openEdit(); // CineStill frame 16: D+2 M−1
    expect(document.querySelector('[data-component="LabRecipe"]')?.textContent).toContain('None');
    await act(async () => runCommand('recipes.save'));
    await settle();
    expect(d().recipes).toEqual([{ name: 'New recipe', steps: { ...frame().edit.lab } }]);
    const name = document.activeElement as HTMLInputElement;
    expect(name.id).toBe('named-name');
    fireEvent.change(name, { target: { value: '  CineStill ·  LED ' } });
    await press('Enter'); // keeps it: leaving the field renames
    expect(d().recipes.map((r) => r.name)).toEqual(['CineStill · LED']);
    expect(document.getElementById('named-0')?.textContent).toBe('▸CineStill · LEDD+2 M−1');
    // A second one is named apart; Esc in the field puts its name back.
    await act(async () => runCommand('recipes.new'));
    await settle();
    fireEvent.change(document.activeElement!, { target: { value: 'Tungsten' } });
    await press('Escape');
    expect(d().recipes.map((r) => r.name)).toEqual(['CineStill · LED', 'New recipe']);
    await press('Escape');
    expect(dialog()).toBeNull();
    // The variant doesn't use either until it's chosen for it.
    expect(variant().recipe).toBeNull();
  });

  it('Save steps as a recipe… on a B&W frame keeps its D and K, not the colour steps it kept from C-41 (#710)', async () => {
    await openEdit(); // CineStill frame 16: D+2 M−1
    await act(() => s().control('process', { type: 'set', value: 'bw' }));
    await settle();
    await act(async () => runCommand('recipes.save'));
    await settle();
    expect(frame().edit.lab).toMatchObject({ d: 2, m: -1 });
    expect(d().recipes[0].steps).toEqual({ d: 2, c: 0, m: 0, y: 0, k: 0, s: 0 });
  });

  it('chosen on the roll page, every frame keeps its own steps and state, and the header names it', async () => {
    await withRecipes();
    s().openRoll('cs');
    render(<App />);
    await settle();
    expect(s().rowSel).toEqual(cs());
    const row = () => screen.getByRole('group', { name: 'Recipe' });
    fireEvent.click(within(row()).getByRole('button', { name: 'LED panel' }));
    await settle();
    expect(d().rollVariant?.recipe).toEqual({ name: 'LED panel', steps: LED });
    expect(d().recipeByStock).toEqual({ 'cinestill-400d': 'LED panel' });
    expect(document.querySelector('[data-component="RollConversion"]')?.textContent).toContain('D+1 M−2 K+3');
    // The library's changes, to frame 16's steps: the variant keeps its copy, and says so.
    await act(() => s().openScan('cs', 15));
    await act(() => backend().call({ type: 'updateRecipe', recipe: 'LED panel', patch: { from: frame().id } }));
    await act(async () => s().openRoll('cs'));
    await settle();
    expect(d().rollVariant?.recipe?.steps).toEqual(LED);
    expect(document.querySelector('[data-component="RollConversion"]')?.textContent).toContain(
      'the library’s has changed since',
    );
    await act(() => s().openScan('cs', 15));
    await settle();
    expect(badge()).toBe('RECIPE · LED panel');
    expect(frame().edit).toMatchObject({ state: 'corrected', lab: { d: 2, m: -1 } });
    expect(frame().steps).toMatchObject({ d: 2, m: -1, k: 0 });
    // None takes it away: one undo in Edit, as a variant's settings are.
    await press('KeyZ');
    await press('Ctrl+KeyZ');
    expect(badge()).toBeNull();
  });

  it('an import starts with the recipe last used with its stock; one chosen wins', async () => {
    await withRecipes(true);
    await act(() => backend().call({ type: 'setVariantRecipe', ...cs(), recipe: 'Tungsten' }));
    render(<App />);
    await settle();
    await act(async () => {
      s().goImport();
      await s().readFolder('/Users/eva/Scans/2026-09-22 ektar');
      s().impSet({ step: 'metadata', stock: d().rolls.cs.stock });
    });
    await settle();
    const select = screen.getByRole('combobox', { name: 'Recipe' }) as HTMLSelectElement;
    expect(select.value).toBe('Tungsten');
    expect(document.querySelector('[data-component="RecipeSelect"]')?.parentElement?.textContent).toContain(
      'last used with this stock',
    );
    fireEvent.change(select, { target: { value: '' } });
    expect(s().imp.recipe).toEqual({ name: null });
    fireEvent.change(select, { target: { value: 'LED panel' } });
    await act(async () => {
      s().impSet({ step: 'setup' });
      await s().changeImport({ flat: 'none' });
      await s().impNext();
    });
    await settle();
    const imported = s().imp.imported!;
    const reply = await backend().call({ type: 'getVariant', scan: imported.scan, variant: 'default' });
    expect(reply.type === 'variant' && reply.variant.recipe).toEqual({ name: 'LED panel', steps: LED });
    expect(d().recipeByStock).toEqual({ 'cinestill-400d': 'LED panel' });
  });

  it('the library by keys: ↑ ↓ j k choose, T takes the frame’s steps, ⌫ twice deletes; variants keep theirs', async () => {
    await withRecipes(true);
    await act(() => backend().call({ type: 'setVariantRecipe', ...cs(), recipe: 'LED panel' }));
    await openEdit();
    await act(async () => runCommand('recipes.open'));
    await settle();
    expect(s().named?.selected).toBe(0);
    await press('ArrowDown');
    await press('KeyK');
    await press('KeyJ');
    expect(s().named?.selected).toBe(1);
    await press('KeyK');
    await press('KeyT');
    expect(d().recipes[0].steps).toEqual(frame().edit.lab);
    expect(s().toastMsg).toBe('“LED panel” takes frame 16’s steps — rolls that use it keep theirs');
    expect(variant().recipe?.steps).toEqual(LED);
    await press('Backspace');
    expect(d().recipes).toHaveLength(2);
    expect(screen.getByRole('button', { name: 'Delete “LED panel”' })).toBeTruthy();
    await press('Backspace');
    expect(d().recipes.map((r) => r.name)).toEqual(['Tungsten']);
    expect(d().recipeByStock).toEqual({});
    expect(variant().recipe).toEqual({ name: 'LED panel', steps: LED });
    expect(badge()).toBe('RECIPE · LED panel');
  });

  it('↵ chooses the selected recipe for the variant on show, as the presets dialog’s does; R renames it (#609)', async () => {
    await withRecipes(true);
    await openEdit();
    await act(async () => runCommand('recipes.open'));
    await settle();
    await press('KeyR');
    expect(document.activeElement?.id).toBe('named-name');
    await press('Escape');
    await press('ArrowDown');
    await press('Enter');
    expect(dialog()).toBeNull();
    expect(variant().recipe).toEqual({ name: 'Tungsten', steps: TUNGSTEN });
    expect(s().toastMsg).toBe('Scan 1 · neutral uses “Tungsten” now');
    expect(badge()).toBe('RECIPE · Tungsten');
    // On the roll page, the variant selected there.
    await act(async () => s().openRoll('cs'));
    await act(async () => runCommand('recipes.open'));
    await settle();
    await press('Enter');
    expect(d().rollVariant?.recipe).toEqual({ name: 'LED panel', steps: LED });
    // In the library none is on show: ↵ says so, and the dialog stays.
    await act(async () => s().goLibrary());
    await act(async () => runCommand('recipes.open'));
    await settle();
    expect(dialog()?.textContent).toContain('Open a roll to use one');
    await press('Enter');
    expect(dialog()).not.toBeNull();
    expect(s().toastMsg).toBe('Open a roll to use a recipe: in Review, Edit or on its roll page');
  });
});
