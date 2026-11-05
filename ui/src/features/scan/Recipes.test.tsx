// Recipes (FR-ADJ-06) on the rendered app and the mock (the real core, as
// WebAssembly): a frame's steps saved as one, chosen in Edit's Lab tab and
// at import, shown in the header and on the roll page, and kept as a copy
// by the variant when the library's changes or goes.
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { backend } from '../../backend';
import type { LabCorrection } from '../../backend/contract.gen';
import { runCommand } from '../../commands';
import { d, frame, openEdit, press, s, settle, variant } from '../../test/edit';

const LED: LabCorrection = { d: 1, c: 0, m: -2, y: 0, k: 3, s: 0 };

async function recipe(name: string, steps = LED) {
  await act(() => backend().call({ type: 'createRecipe', name, steps }));
  await settle();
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

  it('chosen in Edit’s Lab tab: every frame keeps its own steps and state, and the header names it', async () => {
    await recipe('LED panel');
    await openEdit('Lab'); // CineStill frame 16: D+2 M−1
    const lab = () => document.querySelector('[data-component="LabRecipe"]')?.textContent ?? '';
    const row = () => screen.getByRole('group', { name: 'Recipe' });
    fireEvent.click(within(row()).getByRole('button', { name: 'LED panel' }));
    await settle();
    expect(variant().recipe).toEqual({ name: 'LED panel', steps: LED });
    expect(d().recipeByStock).toEqual({ 'cinestill-400d': 'LED panel' });
    expect(badge()).toBe('RECIPE · LED panel');
    expect(frame().edit).toMatchObject({ state: 'corrected', lab: { d: 2, m: -1 } });
    expect(frame().steps).toMatchObject({ d: 2, m: -1, k: 0 });
    expect(lab()).toContain('D+1 M−2 K+3');
    // One change to undo, as a variant's settings are.
    await press('Ctrl+KeyZ');
    expect(badge()).toBeNull();
    await press('Ctrl+Shift+KeyZ');
    expect(badge()).toBe('RECIPE · LED panel');
    // The library's changes: the variant keeps its copy, and says so.
    await act(() => backend().call({ type: 'updateRecipe', recipe: 'LED panel', patch: { steps: { ...LED, y: 2 } } }));
    await settle();
    expect(variant().recipe?.steps).toEqual(LED);
    expect(lab()).toContain('the library’s has changed since: choose it again for its steps now');
    // The roll page shows it, and says where it's changed.
    await act(async () => s().openRoll('cs'));
    await settle();
    expect(s().rowSel).toEqual(cs());
    const section = document.querySelector('[data-component="RollConversion"]');
    expect(section?.textContent).toContain('RecipeLED panel');
    expect(section?.textContent).toContain('choose it again in Edit for its steps now');
    expect(section?.querySelector('[data-ctl]')).toBeNull();
  });

  it('an import starts with the recipe last used with its stock; one chosen wins', async () => {
    await recipe('LED panel');
    await recipe('Tungsten', { ...LED, y: -4 });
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
      s().impSet({ step: 'setup', flat: 'none' });
      await s().impNext();
    });
    await settle();
    const imported = s().imp.imported!;
    const reply = await backend().call({ type: 'getVariant', scan: imported.scan, variant: 'default' });
    expect(reply.type === 'variant' && reply.variant.recipe).toEqual({ name: 'LED panel', steps: LED });
    expect(d().recipeByStock).toEqual({ 'cinestill-400d': 'LED panel' });
  });

  it('the library by keys: ↑ ↓ j k choose, T takes the frame’s steps, ⌫ twice deletes; variants keep theirs', async () => {
    await recipe('LED panel');
    await recipe('Tungsten', { ...LED, y: -4 });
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
});
