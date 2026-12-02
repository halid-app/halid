// The Preferences sheet as rows (FR-DATA-06).
import type { BeforeShows, Control, LabControl, Op, PreviewMode } from '../backend/contract.gen';
import { BEFORE_BADGE, CONTROLS, PRESET_NAMES } from '../domain/controls';
import { selfTestFailed, selfTestText } from '../domain/preview';
import { correctionCommand, STEP_GROUPS } from '../domain/steps';
import { key, keyLabel } from '../keys/describe';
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

const back = (value: string) => `${value} again in Preferences ${keyLabel('prefs.open')}`;

const turned = (control: 'invertDensity' | 'invertColor', what: string, on: boolean) => {
  const { toggle } = CONTROLS[control];
  const [now, before] = on ? [toggle.on, toggle.off] : [toggle.off, toggle.on];
  return `${what} now makes the picture ${now.toLowerCase()}; frames keep their look · ${back(before.toLowerCase())}`;
};

/** Said after a change to what every key does, from the sheet or the palette, with the way back. */
export const KEYS_CHANGED: Partial<Record<Control, (v: Values) => string>> = {
  keyPreset: (v) => {
    const [now, other] = v.keyPreset === 'numpad' ? (['numpad', 'letters'] as const) : (['letters', 'numpad'] as const);
    const plus = keyLabel(correctionCommand('d', 1), ['edit']);
    return `${PRESET_NAMES[now]} keys: ${plus} is +D · ${back(PRESET_NAMES[other])}`;
  },
  invertDensity: (v) => turned('invertDensity', '+D', v.invertDensity === true),
  invertColor: (v) => turned('invertColor', '+C', v.invertColor === true),
};

export interface PreferenceActions {
  set(control: Control, op: Op): void;
  selfTest(): void;
  changeKeys(): void;
  openSetups(): void;
}

export interface PreferenceInput {
  specs: Specs;
  values: Values;
  preview: PreviewMode;
  /** How many of the preset's actions have the user's keys. */
  keysChanged: number;
  setups: number;
}

export function preferenceRows(
  { specs, values, preview, keysChanged, setups }: PreferenceInput,
  act: PreferenceActions,
): Row[] {
  const setting = settingRows(specs, () => values, act.set);
  const shows: BeforeShows = values.beforeShows === 'uncorrected' ? 'uncorrected' : 'auto';
  const plus = keyLabel(correctionCommand('d', 1), ['edit']);
  const minus = keyLabel(correctionCommand('d', -1), ['edit']);
  return [
    // First, as the control that takes the focus: a change shows at once, and goes back as easily.
    group('DISPLAY & PREVIEW'),
    ...setting('theme'),
    ...setting('uiScale'),
    // FR-VIEW-01.
    ...setting('beforeShows', { label: `Hold ${keyLabel('view.before')} shows` }),
    note('badge', 'Badge', BEFORE_BADGE[shows], 'secondary'),
    // FR-VIEW-05.
    ...setting('previewRendering', { label: 'Rendering' }),
    note('selfTest', 'GPU self-test', selfTestText(preview), selfTestFailed(preview) ? 'fg' : 'secondary'),
    {
      type: 'buttons',
      key: 'selfTestAgain',
      buttons: [{ id: 'selfTest', label: 'Run the self-test again', run: act.selfTest }],
    },
    // What every key does (FR-KEY-02, -06; FR-LAB-05).
    group('KEYS'),
    ...setting('keyPreset'),
    { type: 'buttons', key: 'keys', buttons: [{ id: 'changeKeys', label: 'Change keys…', run: act.changeKeys }] },
    ...(keysChanged ? [note('keysChanged', '', `${keysChanged} changed from the preset`, 'tertiary', true)] : []),
    note('tone', names(STEP_GROUPS.tone), keysOf(STEP_GROUPS.tone), 'secondary'),
    note('colour', names(STEP_GROUPS.colour), keysOf(STEP_GROUPS.colour), 'secondary'),
    note('pairs', '', `The + key first: ${plus} is +D, ${minus} is −D`, 'tertiary', true),
    ...setting('invertDensity'),
    ...setting('invertColor'),
    {
      type: 'line',
      key: 'signs',
      text: 'Your frames keep their look either way: only the keys and the step readouts turn round.',
    },
    group('STEP SIZES'),
    ...setting('stepDensity'),
    ...setting('stepColor'),
    ...setting('stepContrast'),
    ...setting('stepSaturation'),
    ...setting('coarseMultiplier'),
    group('ROLLS'),
    // FR-LENS-02: the rig's home, besides the import and the palette.
    { type: 'buttons', key: 'setups', buttons: [{ id: 'openSetups', label: 'Scan setups…', run: act.openSetups }] },
    note('setupsNote', '', setupsText(setups), 'tertiary', true),
    // FR-LAB-19.
    ...setting('skipBlanks'),
    note(
      'skipBlanksNote',
      '',
      ['Blank frames and fogged leader start Skipped · ', key('frame.skip'), ' brings one back'],
      'tertiary',
      true,
    ),
    // FR-GEO-11.
    ...setting('teachFromPlaced'),
    note(
      'teachFromPlacedNote',
      '',
      'The frames placed again stay marked CHECK CROP, for you to check',
      'tertiary',
      true,
    ),
    // NFR-DIST-02, NFR-PRIV-01.
    group('UPDATES'),
    ...setting('checkUpdates'),
    note(
      'checkUpdatesNote',
      '',
      'Off, Halid makes no network requests. Help checks now, whenever you ask.',
      'tertiary',
      true,
    ),
  ];
}
