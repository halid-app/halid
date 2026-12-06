// Remapping (FR-KEY-06): a key rebound changes everything made from it; a key already taken is refused.
import { describe, expect, it } from 'vitest';
import type { KeyOverride } from '../backend/contract.gen';
import { parseKeys, sameChord } from './chord';
import { keymapFor, LETTERS, NUMPAD, type Action, type Binding } from './keymap';
import { importable, keyGroups, overridesText, refusal, rebindable, withKeys, withPresetKeys } from './remap';

const on = (keymap: readonly Binding[], scope: string, keys: string) => {
  const want = parseKeys(keys);
  return keymap
    .filter((b) => b.scope === scope && b.keys.length === want.length && b.keys.every((c, i) => sameChord(c, want[i])))
    .map((b) => b.command);
};
const action = (scope: Action['scope'], command: Action['command'], args?: unknown): Action => ({
  scope,
  command,
  args,
});
const why = (a: Action, keys: string) => refusal(LETTERS, a, parseKeys(keys));

const DENSITY_UP = action('edit', 'lab.density.increase');
const CROP = action('edit', 'edit.crop');

describe('remapping (FR-KEY-06)', () => {
  it('leaves a row’s place unsaid where its group’s title names it alone', () => {
    const groups = keyGroups('letters', []);
    const where = (title: string) => new Set(groups.find((g) => g.title === title)!.rows.map((r) => r.where));
    expect(where('CORRECTIONS · EDIT')).toEqual(new Set(['']));
    // Four places in one title: each row still says which.
    expect([...where('LIBRARY · ROLL · IMPORT · REVIEW')].every(Boolean)).toBe(true);
  });

  it('groups what the shortcut sheet doesn’t list by where it works, a place with one action under OTHER', () => {
    const groups = keyGroups('letters', []);
    const recipes = groups.find((g) => g.title === 'RECIPE LIBRARY')!;
    expect(recipes.rows.map((r) => r.label)).toContain('The one above');
    expect(new Set(recipes.rows.map((r) => r.where))).toEqual(new Set(['']));
    // A sheet group named for the place takes it.
    expect(groups.find((g) => g.title === 'EVERYWHERE')!.rows.map((r) => r.label)).toContain('Focus previous control');
    const other = groups.at(-1)!;
    expect(other.title).toBe('OTHER');
    expect(other.rows.find((r) => r.label === 'Quit and cancel the export')!.where).toBe('Quit while exporting');
    expect(other.rows.some((r) => r.where === 'the recipe library')).toBe(false);
    // The library's undo is the frame's row's keys (#687).
    expect(groups.find((g) => g.title === 'GO')!.rows.map((r) => r.action.command)).toContain('library.undo');
    // A search that leaves one row of a place keeps it in the place's group.
    expect(keyGroups('letters', [], 'take this frame').map((g) => g.title)).toEqual(['RECIPE LIBRARY']);
  });

  it('rebinds a correction key and all it makes: coarse, a control’s silence, Review’s reminder', () => {
    const map = keymapFor('letters', withKeys([], 'letters', DENSITY_UP, ['Q']));
    expect(on(map, 'edit', 'Q')).toEqual(['lab.density.increase']);
    expect(on(map, 'edit', 'Shift+Q')).toEqual(['lab.density.increase']);
    expect(on(map, 'controls', 'Q')).toEqual(['control.ignore']);
    expect(on(map, 'review', 'Q')).toEqual(['review.pointToEdit']);
    // W is free again, everywhere it was.
    for (const scope of ['edit', 'controls', 'review']) expect(on(map, scope, 'W')).toEqual([]);
  });

  it('refuses a key taken in the same context, naming the action that has it', () => {
    expect(why(CROP, 'W')).toEqual({ type: 'taken', by: DENSITY_UP });
    // Everywhere's keys are Edit's too.
    expect(why(CROP, 'Ctrl+E')).toEqual({ type: 'taken', by: action('global', 'export.open') });
    // The library and Edit never look a key up together: C is free there.
    expect(why(action('library', 'library.openScan'), 'C')).toBeNull();
    // A sequence's first key is taken by it: g starts g g.
    expect(why(action('library', 'library.openScan'), 'g')).toEqual({
      type: 'taken',
      by: action('library', 'library.first'),
    });
  });

  it('refuses the menu’s keys and the clipboard’s, and Shift on a correction', () => {
    expect(why(CROP, 'Ctrl+H')).toEqual({ type: 'menu', item: 'hide' });
    expect(why(action('global', 'app.quit'), 'Ctrl+Q')).toBeNull();
    expect(why(CROP, 'Ctrl+C')).toEqual({ type: 'clipboard' });
    expect(why(DENSITY_UP, 'Shift+Q')).toEqual({ type: 'coarse' });
  });

  it('lets a Review key take a correction key there: the reminder gives way', () => {
    const next = action('review', 'frame.next');
    expect(why(next, 'W')).toBeNull();
    const map = keymapFor('letters', withKeys([], 'letters', next, ['W']));
    expect(on(map, 'review', 'W')).toEqual(['frame.next']);
    // l is free, and Yellow −'s L again: Review's reminder.
    expect(on(map, 'review', 'l')).toEqual(['review.pointToEdit']);
  });

  it('goes back to the preset: one action, or all', () => {
    const one = withKeys([], 'letters', CROP, ['Shift+G']);
    expect(one).toHaveLength(1);
    // The preset's own keys need no override.
    expect(withKeys(one, 'letters', CROP, ['C'])).toEqual([]);
    const two = withKeys(withKeys(one, 'numpad', CROP, ['Shift+G']), 'letters', DENSITY_UP, ['Q']);
    expect(withPresetKeys(two, 'letters', CROP).map((o) => o.command)).toEqual(['edit.crop', 'lab.density.increase']);
    expect(withPresetKeys(two, 'letters', null).map((o) => o.preset)).toEqual(['numpad']);
  });

  it('takes from a file only what this app can: known actions, a key, keys that parse and clash with nothing', () => {
    const o = (command: string, keys: string[], args?: unknown): KeyOverride => ({
      preset: 'letters',
      scope: 'edit',
      command,
      ...(args === undefined ? {} : { args: args as never }),
      keys,
    });
    const { kept, skipped } = importable([
      o('edit.crop', ['Shift+G']),
      o('edit.flip', ['Shift+G']),
      o('edit.nothing', ['F9']),
      o('edit.rotateLeft', ['Ctrl+++']),
      o('edit.rotateRight', []),
      o('edit.tab', ['Alt+1'], { tab: 'Lab' }),
    ]);
    expect(kept.map((k) => k.command)).toEqual(['edit.crop', 'edit.tab']);
    expect(skipped.map((k) => k.command)).toEqual(['edit.flip', 'edit.nothing', 'edit.rotateLeft', 'edit.rotateRight']);
    // The import says which it left out: by name where this version has the action.
    expect(overridesText(skipped)).toBe('Flip horizontal ⇧G, edit.nothing F9, Rotate 90° left Ctrl+++ and 1 more');
  });

  it('keeps every action a key: one a file edited by hand leaves none is the preset’s, and a bad key is left out', () => {
    const o = (scope: string, command: string, keys: string[]): KeyOverride => ({
      preset: 'letters',
      scope,
      command,
      keys,
    });
    const map = keymapFor('letters', [
      o('scan', 'view.toggleEdit', []),
      o('edit', 'edit.crop', ['toString']),
      o('edit', 'lab.density.increase', ['toString', 'Q']),
    ]);
    expect(on(map, 'scan', 'Z')).toEqual(['view.toggleEdit']);
    expect(on(map, 'edit', 'C')).toEqual(['edit.crop']);
    expect(on(map, 'edit', 'Q')).toEqual(['lab.density.increase']);
    expect(on(map, 'edit', 'W')).toEqual([]);
  });

  it('can rebind every key of a page, a mode, a dialog or everywhere, and no focused component’s', () => {
    const scopes = new Set(rebindable(LETTERS).map((a) => a.action.scope));
    expect([...scopes]).toEqual(
      expect.arrayContaining(['global', 'library', 'roll', 'scan', 'review', 'edit', 'mode', 'dialog.export']),
    );
    for (const fixed of ['controls', 'palette', 'textInput', 'dateField', 'dialog.keymap', 'dialog.replaceKeys'])
      expect(scopes.has(fixed as never)).toBe(false);
    expect(rebindable(NUMPAD).some((a) => a.action.command === 'lab.density.increase')).toBe(true);
  });
});
