// The named libraries' commands: recipes and export presets.
import { useApp } from '../store/app';
import { blurActive, IDS, resetField } from '../store/dom';
import { defineCommands } from './define';

const s = () => useApp.getState();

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
  'nameField.keep': {
    title: 'Keep the name',
    run: () => {
      if (nameField()) blurActive();
    },
  },
  'nameField.revert': {
    title: 'Put the name back',
    run: () => {
      const field = nameField();
      if (!field) return;
      resetField(field.id);
      blurActive();
    },
  },
});
