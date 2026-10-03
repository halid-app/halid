// Preferences (FR-DATA-06): the sheet (`Ctrl ,`), and from the palette the
// key preset and the step sign conventions. Every change is a preference's
// control, set or nudged; the backend saves them.
import type { KeyPreset } from '../backend/contract.gen';
import { useApp } from '../store/app';
import { defineCommands } from './define';

const s = () => useApp.getState();

export const prefsCommands = defineCommands({
  'prefs.open': { title: 'Preferences…', run: () => s().setOverlay('prefs') },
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
});
