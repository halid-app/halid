// The export presets' commands (FR-EXP-08): open them, and save the
// settings in use into the chosen one or a new one.
import { useApp } from '../store/app';
import { useData } from '../store/data';
import { defineCommands } from './define';

const s = () => useApp.getState();

export const presetCommands = defineCommands({
  'presets.open': { title: 'Export presets', run: () => s().openNamed('presets') },
  'presets.save': {
    title: 'Save the settings into the chosen preset',
    enabled: () => !!useData.getState().preferences?.exportPreset,
    run: () => void s().savePreset(),
  },
  'presets.saveAs': { title: 'Save the settings as a new preset…', run: () => void s().savePresetAs() },
});
