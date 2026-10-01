// Preferences from the palette (FR-DATA-06): the key preset and the step
// sign conventions. Step sizes have no settings screen yet: they're edited
// in preferences.json.
import type { KeyPreset } from '../backend/contract.gen';
import { useApp } from '../store/app';
import { defineCommands } from './define';

const s = () => useApp.getState();

export const prefsCommands = defineCommands({
  'prefs.setKeys': {
    title: 'Use a key preset',
    run: (a: { keys: KeyPreset }) => void s().setPreferences((p) => ({ ...p, keys: a.keys })),
  },
  'prefs.invertDensity': {
    title: 'Turn the density keys round',
    run: () => void s().setPreferences((p) => ({ ...p, steps: { ...p.steps, invertDensity: !p.steps.invertDensity } })),
  },
  'prefs.invertColor': {
    title: 'Turn the colour keys round',
    run: () => void s().setPreferences((p) => ({ ...p, steps: { ...p.steps, invertColor: !p.steps.invertColor } })),
  },
});
