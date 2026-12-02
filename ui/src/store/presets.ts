// Export presets (FR-EXP-08): the list is a named library (store/named.ts); the rules are the backend's.
import { editName, type NamedKind } from './named';
import type { OverlayHost } from './overlays';
import type { SliceHost } from './slice';

export interface PresetActions {
  /** Every export setting becomes the preset's; none leaves them as they are. */
  choosePreset(preset: string | null): Promise<void>;
  /** The presets dialog's ↵: the selected preset is chosen, and the dialog closes. */
  chooseSelectedPreset(): Promise<void>;
  /** Save: the settings in use into the chosen preset. */
  savePreset(): Promise<void>;
  /** Save as new…: a preset from the settings in use, its name ready to be typed over. */
  savePresetAs(): Promise<void>;
}

export interface PresetHost
  extends Pick<SliceHost<unknown>, 'send' | 'toast'>, Pick<OverlayHost<'presets', never>, 'close'> {
  openNamed(kind: NamedKind, select?: number | string): void;
  chosen(): string | null;
  /** The presets dialog's selected one. */
  selected(): string | null;
}

export function presetActions(host: PresetHost): PresetActions {
  return {
    async choosePreset(preset) {
      await host.send({ type: 'chooseExportPreset', preset });
    },
    async chooseSelectedPreset() {
      const preset = host.selected();
      if (!preset || !(await host.send({ type: 'chooseExportPreset', preset }))) return;
      host.close();
      host.toast(`Every export setting is “${preset}”’s now`);
    },
    async savePreset() {
      const preset = host.chosen();
      if (preset && (await host.send({ type: 'saveExportPreset', preset })))
        host.toast(`The settings in use are “${preset}” now`);
    },
    async savePresetAs() {
      const r = await host.send({ type: 'createExportPreset', name: 'New preset' });
      if (r?.type !== 'exportPreset') return;
      host.openNamed('presets', r.preset.name);
      editName();
    },
  };
}
