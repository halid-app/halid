// The Preferences sheet as rows (FR-DATA-06; the handoff's v6 Preferences):
// the correction keys, the way to Keys (FR-KEY-06), what + does, the step
// sizes, preview rendering and the GPU's self-test, what before/after
// shows, and the theme and the UI's scale (NFR-ACC-01).
import type { BeforeShows, Control, LabControl, Op, PreviewMode } from '../backend/contract.gen';
import { correctionCommand } from '../commands/frame';
import { BEFORE_BADGE } from '../domain/controls';
import { selfTestFailed, selfTestText } from '../domain/preview';
import { STEP_GROUPS } from '../domain/steps';
import { keyLabel } from '../keys/describe';
import type { Values } from '../store/data';
import { settingControl, type Overrides, type Specs } from './model';
import { controlRow, group, note, type Row } from './rows';

/** A step's + and − keys: "W S", or "7 4" on the keypad. */
const pair = (k: LabControl) =>
  [1, -1].map((d) => keyLabel(correctionCommand(k, d as 1 | -1), ['edit']).replace(/^Num /, '')).join(' ');

const keysOf = (group: readonly LabControl[]) => group.map(pair).join(' · ');

const names = (group: readonly LabControl[]) => group.map((k) => k.toUpperCase()).join(' · ');

export interface PreferenceActions {
  set(control: Control, op: Op): void;
  /** Run the GPU self-test again. */
  selfTest(): void;
  /** Open Keys, to change an action's keys. */
  changeKeys(): void;
}

export interface PreferenceInput {
  specs: Specs;
  values: Values;
  preview: PreviewMode;
  /** How many of the preset's actions have the user's keys. */
  keysChanged: number;
}

export function preferenceRows(
  { specs, values, preview, keysChanged }: PreferenceInput,
  act: PreferenceActions,
): Row[] {
  const set = act.set;
  const setting = (control: Control, over?: Overrides): Row[] => {
    const spec = specs[control];
    return spec ? [controlRow(settingControl(spec, values[control], (op) => set(control, op), over))] : [];
  };
  const darker = values.invertDensity !== true;
  const addsCyan = values.invertColor !== true;
  const shows: BeforeShows = values.beforeShows === 'uncorrected' ? 'uncorrected' : 'auto';
  return [
    group('CORRECTION KEYS'),
    ...setting('keyPreset'),
    { type: 'buttons', key: 'keys', buttons: [{ id: 'changeKeys', label: 'Change keys…', run: act.changeKeys }] },
    ...(keysChanged ? [note('keysChanged', '', `${keysChanged} changed from the preset`, 'soft')] : []),
    note('tone', names(STEP_GROUPS.tone), keysOf(STEP_GROUPS.tone)),
    note('colour', names(STEP_GROUPS.colour), keysOf(STEP_GROUPS.colour)),
    ...setting('invertDensity'),
    note('density', '', `+D makes the picture ${darker ? 'darker' : 'lighter'}`, 'soft'),
    ...setting('invertColor'),
    note('color', '', `+C ${addsCyan ? 'adds cyan to' : 'takes cyan out of'} the picture`, 'soft'),
    group('STEP SIZES'),
    ...setting('stepDensity'),
    ...setting('stepColor'),
    ...setting('stepContrast'),
    ...setting('stepSaturation'),
    ...setting('coarseMultiplier'),
    // FR-LAB-19.
    group('ANALYSIS'),
    ...setting('skipBlanks'),
    note(
      'skipBlanksNote',
      '',
      `Blank frames and fogged leader start Skipped · ${keyLabel('frame.skip')} brings one back`,
      'soft',
    ),
    // NFR-DIST-02, NFR-PRIV-01.
    group('UPDATES'),
    ...setting('checkUpdates'),
    note('checkUpdatesNote', '', 'Off, Halid makes no network requests. Help checks now, whenever you ask.', 'soft'),
    group('PREVIEW RENDERING'),
    ...setting('previewRendering', { label: 'Rendering' }),
    note('selfTest', 'GPU self-test', selfTestText(preview), selfTestFailed(preview) ? 'fg' : 'soft'),
    {
      type: 'buttons',
      key: 'selfTestAgain',
      buttons: [{ id: 'selfTest', label: 'Run the self-test again', run: act.selfTest }],
    },
    group(`BEFORE / AFTER  ${keyLabel('view.before')}`),
    ...setting('beforeShows', { label: `Hold ${keyLabel('view.before')} shows` }),
    note('badge', 'Badge', BEFORE_BADGE[shows], 'soft'),
    // NFR-ACC-01.
    group('DISPLAY'),
    ...setting('theme'),
    ...setting('uiScale'),
  ];
}
