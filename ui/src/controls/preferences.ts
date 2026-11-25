// The Preferences sheet as rows (FR-DATA-06).
import type { BeforeShows, Control, LabControl, Op, PreviewMode } from '../backend/contract.gen';
import { BEFORE_BADGE } from '../domain/controls';
import { selfTestFailed, selfTestText } from '../domain/preview';
import { correctionCommand, STEP_GROUPS } from '../domain/steps';
import { keyLabel } from '../keys/describe';
import type { Values } from '../store/data';
import type { Specs } from './model';
import { group, note, settingRows, type Row } from './rows';

/** A step's + and − keys: "W S", or "7 4" on the keypad. */
const pair = (k: LabControl) =>
  [1, -1].map((d) => keyLabel(correctionCommand(k, d as 1 | -1), ['edit']).replace(/^Num /, '')).join(' ');

const keysOf = (group: readonly LabControl[]) => group.map(pair).join(' · ');

const names = (group: readonly LabControl[]) => group.map((k) => k.toUpperCase()).join(' · ');

/** "3 setups · the rig you scan with: …"; none until one is made. */
const setupsText = (n: number) =>
  n
    ? `${n} setup${n === 1 ? '' : 's'} · the rig you scan with: light, lens, flat-field and film side`
    : 'None yet · make one here, or when you import a roll';

export interface PreferenceActions {
  set(control: Control, op: Op): void;
  /** Run the GPU self-test again. */
  selfTest(): void;
  /** Open Keys, to change an action's keys. */
  changeKeys(): void;
  /** Open the scan-setup library (FR-LENS-02). */
  openSetups(): void;
}

export interface PreferenceInput {
  specs: Specs;
  values: Values;
  preview: PreviewMode;
  /** How many of the preset's actions have the user's keys. */
  keysChanged: number;
  /** How many scan setups the library has. */
  setups: number;
}

export function preferenceRows(
  { specs, values, preview, keysChanged, setups }: PreferenceInput,
  act: PreferenceActions,
): Row[] {
  const setting = settingRows(specs, () => values, act.set);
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
    // FR-LENS-02: the rig's home, besides the import and the palette.
    group('SCAN SETUPS'),
    { type: 'buttons', key: 'setups', buttons: [{ id: 'openSetups', label: 'Scan setups…', run: act.openSetups }] },
    note('setupsNote', '', setupsText(setups), 'soft'),
    // FR-LAB-19.
    group('ANALYSIS'),
    ...setting('skipBlanks'),
    note(
      'skipBlanksNote',
      '',
      `Blank frames and fogged leader start Skipped · ${keyLabel('frame.skip')} brings one back`,
      'soft',
    ),
    // FR-GEO-11.
    ...setting('teachFromPlaced'),
    note('teachFromPlacedNote', '', 'The frames placed again stay marked CHECK CROP, for you to check', 'soft'),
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
