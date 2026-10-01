// The desktop app's native menu (app/menu.json, macOS only) must not take a key
// the key map uses outside text fields, so a key never means one thing to the
// menu and another to the app (#9). The menu's Cut, Copy, Paste and Select All
// are there for text fields, where the key map leaves those keys to the field.
import { describe, expect, it } from 'vitest';
import menuJson from '../../../app/menu.json';
import { parseKeys, sameChord } from './chord';
import { KEYMAP, type Binding } from './keymap';

interface MenuSpec {
  keys: Record<string, string>;
}

const MENU: MenuSpec = menuJson;

/** Bindings outside text fields that use any of `menu`'s shortcuts, as readable lines. */
function clashes(menu: MenuSpec, keymap: readonly Binding[]): string[] {
  return Object.entries(menu.keys).flatMap(([item, keys]) => {
    const [chord] = parseKeys(keys);
    return keymap
      .filter((b) => b.scope !== 'textInput' && b.keys.some((c) => sameChord(c, chord)))
      .map((b) => `menu "${item}" (${keys}) takes ${b.command} in ${b.scope}`);
  });
}

describe('native menu', () => {
  it('lists the shortcuts of its items', () => {
    expect(MENU.keys).toMatchObject({ quit: 'Ctrl+Q', copy: 'Ctrl+C', paste: 'Ctrl+V' });
  });

  it('takes no key the key map uses outside text fields', () => {
    expect(clashes(MENU, KEYMAP)).toEqual([]);
  });

  it('would catch a menu item that shadows a binding', () => {
    // An Undo item would take Ctrl Z from the app's own undo.
    expect(clashes({ keys: { undo: 'Ctrl+Z' } }, KEYMAP)).toEqual([
      'menu "undo" (Ctrl+Z) takes frame.undo in scan',
      'menu "undo" (Ctrl+Z) takes library.undo in global',
    ]);
  });
});
