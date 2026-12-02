// Preferences (FR-DATA-06) and Keys (FR-KEY-06): every change is a preference's control, set or cycled.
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
    title: '+D makes the picture darker or lighter',
    run: (a: { invert: boolean }) => void s().setPreference('invertDensity', { type: 'set', value: a.invert }),
  },
  'prefs.invertColor': {
    title: '+C makes the picture more or less cyan',
    run: (a: { invert: boolean }) => void s().setPreference('invertColor', { type: 'set', value: a.invert }),
  },

  'keymap.open': { title: 'Change keys…', run: () => s().openRemap() },
  'keymap.next': { title: 'Next action', run: () => s().moveRemap(1) },
  'keymap.previous': { title: 'Previous action', run: () => s().moveRemap(-1) },
  'keymap.change': { title: 'Change its key', run: () => s().changeKey() },
  'keymap.reset': { title: 'Back to the preset’s key', run: () => s().resetKey() },
  'keymap.search': { title: 'Search the actions', run: () => void focusById(IDS.keymapSearch) },
  'keymap.resetAll': { title: 'Every key back to the preset’s…', run: () => s().resetAllKeys() },
  'keymap.replace': { title: 'Replace the key changes', run: () => void s().replaceKeys() },
  'keymap.export': { title: 'Export the key map…', run: () => void s().exportKeys() },
  'keymap.import': { title: 'Import a key map…', run: () => void s().importKeys() },
});
