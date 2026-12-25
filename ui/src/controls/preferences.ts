// The Preferences sheet as rows (FR-DATA-06).
import type { BeforeShows, Control, LabControl, Op, PreviewMode } from '../backend/contract.gen';
import { BEFORE_BADGE, CONTROLS, PRESET_NAMES } from '../domain/controls';
import { selfTestFailed, selfTestText } from '../domain/preview';
import { correctionCommand, STEP_EFFECTS, STEP_GROUPS, STEP_NAMES, turnedRound } from '../domain/steps';
import { modifierCap } from '../keys/chord';
import { key, keyLabel } from '../keys/describe';
import { COARSE } from '../keys/keymap';
import type { Values } from '../store/data';
import type { ControlModel, Specs } from './model';
import { controlsIn, group, note, settingRows, type DeckKey, type KeyPanel, type Row } from './rows';

/** A step's key up or down: "W", or "7" for Num 7 on the keypad. */
const deckKey = (k: LabControl, direction: 1 | -1, more: boolean, changed: readonly string[]): DeckKey => {
  const command = correctionCommand(k, direction);
  return {
    cap: keyLabel(command, ['edit']).replace(/^Num /, ''),
    effect: STEP_EFFECTS[k][more ? 0 : 1],
    more,
    changed: changed.includes(command),
  };
};

const keyPanel = (
  title: string,
  steps: readonly LabControl[],
  invert: { density: boolean; color: boolean },
  changed: readonly string[],
  sign: ControlModel | null,
): KeyPanel => ({
  title,
  steps: steps.map((k) => {
    const flipped = turnedRound(k, invert);
    return { k, name: STEP_NAMES[k], up: deckKey(k, 1, !flipped, changed), down: deckKey(k, -1, flipped, changed) };
  }),
  sign,
});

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
  /** The commands whose keys in the preset are the user's. */
  keysChanged: readonly string[];
  setups: number;
  /** The build can update (NFR-DIST-02); without its key, nothing here asks. */
  updatable: boolean;
}

export function preferenceRows(
  { specs, values, preview, keysChanged, setups, updatable }: PreferenceInput,
  act: PreferenceActions,
): Row[] {
  const setting = settingRows(specs, () => values, act.set);
  const sign = (control: Control) => controlsIn(setting(control))[0] ?? null;
  const shows: BeforeShows = values.beforeShows === 'uncorrected' ? 'uncorrected' : 'auto';
  const invert = { density: values.invertDensity === true, color: values.invertColor === true };
  const coarse = controlsIn(setting('coarseMultiplier'))[0]?.text ?? '';
  return [
    // First, as the control that takes the focus: a change shows at once, and goes back as easily.
    group('DISPLAY & PREVIEW'),
    ...setting('theme'),
    ...setting('uiScale'),
    // FR-LAB-01.
    ...setting('editFilmstrip'),
    note('editFilmstripNote', '', ['In Edit, ', key('edit.toggleFilmstrip'), ' hides and shows it'], 'tertiary', true),
    // FR-VIEW-01.
    ...setting('beforeShows', { label: 'Before shows' }),
    note(
      'badge',
      '',
      ['Hold ', key('view.before'), ` to see it · the badge reads ${BEFORE_BADGE[shows]}`],
      'tertiary',
      true,
    ),
    // FR-VIEW-05.
    ...setting('previewRendering', { label: 'Rendering' }),
    note('selfTest', 'GPU self-test', selfTestText(preview), selfTestFailed(preview) ? 'fg' : 'secondary'),
    {
      type: 'buttons',
      key: 'selfTestAgain',
      buttons: [{ id: 'selfTest', label: 'Run the self-test again', run: act.selfTest }],
    },
    // How the hands work (FR-KEY-02, -06; FR-LAB-05).
    group('KEYS'),
    ...setting('keyPreset'),
    { type: 'buttons', key: 'keys', buttons: [{ id: 'changeKeys', label: 'Change keys…', run: act.changeKeys }] },
    ...(keysChanged.length
      ? [note('keysChanged', '', `${keysChanged.length} changed from the preset`, 'tertiary', true)]
      : []),
    {
      type: 'keys',
      key: 'keyDeck',
      panels: [
        keyPanel('TONE', STEP_GROUPS.tone, invert, keysChanged, sign('invertDensity')),
        keyPanel('COLOUR', STEP_GROUPS.colour, invert, keysChanged, sign('invertColor')),
      ],
    },
    {
      type: 'line',
      key: 'signs',
      text: [
        { key: modifierCap(COARSE) },
        ` with any of them: ${coarse} steps. Your frames keep their look either way: only the keys and the step readouts turn round.`,
      ],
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
    ...(updatable
      ? [
          group('UPDATES'),
          ...setting('checkUpdates'),
          note(
            'checkUpdatesNote',
            '',
            'Off, Halid makes no network requests. Help checks now, whenever you ask.',
            'tertiary',
            true,
          ),
        ]
      : []),
  ];
}
