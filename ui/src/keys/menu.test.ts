// The desktop app's native menu (app/menu.json, macOS only) must not take a key
// the key map uses outside text fields, so a key never means one thing to the
// menu and another to the app (#9). The menu's Cut, Copy, Paste and Select All
// are there for text fields, where the key map leaves those keys to the field.
import { describe, expect, it } from 'vitest';
import type { CommandId } from '../commands';
import menuJson from '../../../app/menu.json';
import { parseKeys, sameChord } from './chord';
import { CLIPBOARD } from './clipboardKeys';
import { KEYMAPS, LETTERS, type Binding } from './keymap';

interface MenuSpec {
  keys: Record<string, string>;
}

const MENU: MenuSpec = menuJson;

/**
 * Menu items the key map runs too, for Windows and Linux, which have no
 * menu bar: the same key means the same there (the menu's Quit is the
 * app's own, which asks first while exporting).
 */
const SAME: Record<string, CommandId> = { quit: 'app.quit' };

/** Bindings outside text fields that use any of `menu`'s shortcuts for something else, as readable lines. */
function clashes(menu: MenuSpec, keymap: readonly Binding[]): string[] {
  return Object.entries(menu.keys).flatMap(([item, keys]) => {
    const [chord] = parseKeys(keys);
    return keymap
      .filter((b) => b.scope !== 'textInput' && b.command !== SAME[item] && b.keys.some((c) => sameChord(c, chord)))
      .map((b) => `menu "${item}" (${keys}) takes ${b.command} in ${b.scope}`);
  });
}

describe('native menu', () => {
  it('lists the shortcuts of its items', () => {
    expect(MENU.keys).toMatchObject({ quit: 'Ctrl+Q', copy: 'Ctrl+C', paste: 'Ctrl+V' });
  });

  it('has the Copy and Paste the app reads in Review and Edit (FR-ROLL-01)', () => {
    expect(MENU.keys).toMatchObject(CLIPBOARD);
  });

  it('takes no key either preset uses outside text fields', () => {
    for (const keymap of Object.values(KEYMAPS)) expect(clashes(MENU, keymap)).toEqual([]);
  });

  it('would catch a menu item that shadows a binding', () => {
    // An Undo item would take Ctrl Z from the app's own undo.
    expect(clashes({ keys: { undo: 'Ctrl+Z' } }, LETTERS)).toEqual([
      'menu "undo" (Ctrl+Z) takes frame.undo in scan',
      'menu "undo" (Ctrl+Z) takes library.undo in global',
    ]);
  });
});
