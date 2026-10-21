// Export presets (FR-EXP-08), a slice of the app store: choosing one, and
// saving the settings in use into the chosen one or a new one. The list is
// a named library (store/named.ts); the rules are the backend's.
import type { Reply, Request } from '../backend/contract.gen';
import type { Messages } from './messages';
import { editName, type NamedKind } from './named';

export interface PresetActions {
  /** Every export setting becomes the preset's; none leaves them as they are. */
  choosePreset(preset: string | null): Promise<void>;
  /** Save: the settings in use into the chosen preset. */
  savePreset(): Promise<void>;
  /** Save as new…: a preset from the settings in use, its name ready to be typed over. */
  savePresetAs(): Promise<void>;
}

export interface PresetHost {
  send(command: Request, messages?: Messages): Promise<Reply | null>;
  toast(msg: string): void;
  openNamed(kind: NamedKind, select?: number | string): void;
  /** The preset the preferences name as chosen. */
  chosen(): string | null;
}

export function presetActions(host: PresetHost): PresetActions {
  return {
    async choosePreset(preset) {
      await host.send({ type: 'chooseExportPreset', preset });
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
