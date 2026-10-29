// Preferences (FR-DATA-06): the sheet (`Ctrl ,`), and from the palette the
// key preset and the step sign conventions. Every change is a preference's
// control, set or nudged; the backend saves them. And the Keys dialog
// (FR-KEY-06), where an action's keys are changed.
import type { KeyPreset } from '../backend/contract.gen';
import { useApp } from '../store/app';
import { focusById, IDS } from '../store/dom';
import { defineCommands } from './define';

const s = () => useApp.getState();

export const prefsCommands = defineCommands({
  'prefs.open': { title: 'Preferences…', run: () => s().openOverlay('prefs') },
  'prefs.setKeys': {
    title: 'Use a key preset',
    run: (a: { keys: KeyPreset }) => void s().setPreference('keyPreset', { type: 'set', value: a.keys }),
  },
  'prefs.invertDensity': {
    title: 'Turn the density keys round',
    run: () => void s().setPreference('invertDensity', { type: 'nudge', direction: 'increase', coarse: false }),
  },
  'prefs.invertColor': {
    title: 'Turn the colour keys round',
    run: () => void s().setPreference('invertColor', { type: 'nudge', direction: 'increase', coarse: false }),
  },

  'keymap.open': { title: 'Change keys…', run: () => s().openRemap() },
  'keymap.next': { title: 'Next action', run: () => s().moveRemap(1) },
  'keymap.previous': { title: 'Previous action', run: () => s().moveRemap(-1) },
  'keymap.change': { title: 'Change its key', run: () => s().changeKey() },
  'keymap.reset': { title: 'Back to the preset’s key', run: () => s().resetKey() },
  'keymap.search': { title: 'Search the actions', run: () => void focusById(IDS.keymapSearch) },
  'keymap.resetAll': { title: 'Every key back to the preset’s', run: () => void s().resetAllKeys() },
  'keymap.export': { title: 'Export the key map…', run: () => void s().exportKeys() },
  'keymap.import': { title: 'Import a key map…', run: () => void s().importKeys() },
});
