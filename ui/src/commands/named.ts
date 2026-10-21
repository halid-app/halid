// The named libraries' commands (recipes, export presets): move in the
// open one, edit the selected item's name, and delete it.
import { useApp } from '../store/app';
import { IDS, resetField } from '../store/dom';
import { defineCommands } from './define';

const s = () => useApp.getState();

/** The selected item's name field, if it has focus. */
function nameField(): HTMLInputElement | null {
  const el = document.activeElement;
  return el instanceof HTMLInputElement && el.id === IDS.namedName ? el : null;
}

export const namedCommands = defineCommands({
  'named.up': { title: 'The one above', run: () => s().moveNamed(-1) },
  'named.down': { title: 'The one below', run: () => s().moveNamed(1) },
  'named.enter': { title: 'Edit its name', run: () => s().enterNamed() },
  'named.delete': { title: 'Delete it (asks first)', run: () => void s().deleteNamed() },
  // Its name field: ↵ keeps the name (leaving the field renames it), Esc puts it back.
  'nameField.keep': { title: 'Keep the name', run: () => nameField()?.blur() },
  'nameField.revert': {
    title: 'Put the name back',
    run: () => {
      const field = nameField();
      if (!field) return;
      resetField(field.id);
      field.blur();
    },
  },
});
