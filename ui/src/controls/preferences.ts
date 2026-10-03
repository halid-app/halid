// The Preferences sheet as rows (FR-DATA-06; the handoff's v4 Preferences):
// the correction keys, what + does, the step sizes, and what before/after
// shows. Preview rendering joins it with the GPU previews.
import type { BeforeShows, Control, LabControl, Op } from '../backend/contract.gen';
import { correctionCommand } from '../commands/frame';
import { BEFORE_BADGE } from '../domain/controls';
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

export function preferenceRows(specs: Specs, values: Values, set: (control: Control, op: Op) => void): Row[] {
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
    group(`BEFORE / AFTER  ${keyLabel('view.before')}`),
    ...setting('beforeShows', { label: `Hold ${keyLabel('view.before')} shows` }),
    note('badge', 'Badge', BEFORE_BADGE[shows], 'soft'),
  ];
}
