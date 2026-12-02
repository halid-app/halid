// The native menu (macOS) must not take a key the key map uses outside text fields, where its Cut and Paste are.
import { describe, expect, it } from 'vitest';
import menuJson from '../../../app/menu.json';
import { parseKeys, sameChord } from './chord';
import { CLIPBOARD } from './clipboardKeys';
import { KEYMAPS, LETTERS, type Binding } from './keymap';
import { commandTitle } from '../commands';
import { MENU_COMMANDS, MENU_ITEMS, MENU_RUNS } from './menuKeys';

interface MenuSpec {
  app: string[];
  help: string[];
  labels: Record<string, string>;
  keys: Record<string, string>;
}

/** The application menu's items macOS or the app run itself; the rest are the UI's. */
const NATIVE = ['about', 'separator', 'hide', 'hideOthers', 'showAll', 'quit'];

const MENU: MenuSpec = menuJson;

function clashes(menu: Pick<MenuSpec, 'keys'>, keymap: readonly Binding[]): string[] {
  return Object.entries(menu.keys).flatMap(([item, keys]) => {
    const [chord] = parseKeys(keys);
    return keymap
      .filter(
        (b) => b.scope !== 'textInput' && b.command !== MENU_COMMANDS[item] && b.keys.some((c) => sameChord(c, chord)),
      )
      .map((b) => `menu "${item}" (${keys}) takes ${b.command} in ${b.scope}`);
  });
}

describe('native menu', () => {
  it('lists the shortcuts of its items, which remapping can’t take (FR-KEY-06)', () => {
    expect(MENU.keys).toMatchObject({ quit: 'Ctrl+Q', copy: 'Ctrl+C', paste: 'Ctrl+V' });
    expect(Object.fromEntries(Object.entries(MENU_ITEMS).map(([item, { keys }]) => [item, keys]))).toEqual(MENU.keys);
  });

  it('runs a command for each of its items that are the UI’s: Help’s, and Check for Updates… (FR-HELP-03)', () => {
    const items = [...MENU.help, ...MENU.app].filter((i) => !NATIVE.includes(i));
    expect(items).toContain('checkUpdates');
    expect(Object.keys(MENU_RUNS).sort()).toEqual([...items].sort());
    for (const command of Object.values(MENU_RUNS)) expect(commandTitle(command)).toBeTruthy();
  });

  it('names each of the UI’s items by its command’s title, in title case (macOS adds the app’s name)', () => {
    const named = (label: string) => label.replace('{app}', '').toLowerCase();
    for (const [item, command] of Object.entries(MENU_RUNS))
      expect(named(MENU.labels[item]), item).toContain(commandTitle(command).toLowerCase());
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
      'menu "undo" (Ctrl+Z) takes library.undo in libraryPages',
      'menu "undo" (Ctrl+Z) takes frame.undo in edit',
      'menu "undo" (Ctrl+Z) takes mode.undo in mode',
      'menu "undo" (Ctrl+Z) takes review.pointToEdit in review',
    ]);
  });
});
