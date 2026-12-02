// The export presets' commands (FR-EXP-08).
import { useApp } from '../store/app';
import { useData } from '../store/data';
import { defineCommands } from './define';

const s = () => useApp.getState();

export const presetCommands = defineCommands({
  'presets.open': { title: 'Export presets', run: () => s().openNamed('presets') },
  'presets.choose': {
    title: 'Choose the preset: every export setting is set to it',
    enabled: () => !!s().named,
    run: () => void s().chooseSelectedPreset(),
  },
  'presets.save': {
    title: 'Save the settings into the chosen preset',
    enabled: () => !!useData.getState().preferences?.exportPreset,
    run: () => void s().savePreset(),
  },
  'presets.saveAs': { title: 'Save the export settings as a new preset…', run: () => void s().savePresetAs() },
});
