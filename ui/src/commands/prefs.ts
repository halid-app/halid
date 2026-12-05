// Preferences (FR-DATA-06) and Keys (FR-KEY-06): every change is a preference's control, set or cycled.
import type { Direction, KeyPreset, Op } from '../backend/contract.gen';
import { choiceLabel } from '../domain/controls';
import { keyLabel } from '../keys/describe';
import { useApp } from '../store/app';
import { useData } from '../store/data';
import { focusById, IDS } from '../store/dom';
import { defineCommands } from './define';

const s = () => useApp.getState();

/** The UI scale's choices, from the core's catalog, and the one in use. */
function uiScale() {
  const d = useData.getState();
  const kind = d.catalog.controls.find((c) => c.control === 'uiScale')?.kind;
  const choices = kind?.type === 'choice' ? kind.choices : [];
  const byDefault = kind?.type === 'choice' ? kind.default : '';
  return { choices, byDefault, now: String(d.preferenceValues.uiScale ?? byDefault) };
}

/** Found by these from the palette, as no key changes it (NFR-ACC-01). */
const SCALE_WORDS = ['zoom', 'ui scale', 'text size', 'magnify'];

const canScale = (direction: Direction) => {
  const { choices, now } = uiScale();
  const at = choices.indexOf(now);
  return direction === 'increase' ? at < choices.length - 1 : at > 0;
};

/** Says the new scale, and where Preferences keeps it, as the palette's change can't be seen there. */
async function scale(op: Op) {
  await s().setPreference('uiScale', op);
  const { byDefault, now } = uiScale();
  const label = (v: string) => choiceLabel('uiScale', v) ?? v;
  // Short: it shares the hint line, and the smallest page cuts what's past ~40 characters.
  const back = now === byDefault ? '' : `${label(byDefault)} `;
  s().toast(`UI scale ${label(now)} · ${back}in Preferences ${keyLabel('prefs.open')}`);
}

const nudge = (direction: Direction): Op => ({ type: 'nudge', direction, coarse: false });

export const prefsCommands = defineCommands({
  'prefs.open': { title: 'Preferences…', run: () => s().openOverlay('prefs') },
  'prefs.setKeys': {
    title: 'Use a key preset',
    run: (a: { keys: KeyPreset }) => void s().setPreference('keyPreset', { type: 'set', value: a.keys }),
  },
  'prefs.invertDensity': {
    title: '+D makes the picture darker or lighter',
    run: (a: { invert: boolean }) => void s().setPreference('invertDensity', { type: 'set', value: a.invert }),
  },
  'prefs.invertColor': {
    title: '+C makes the picture more or less cyan',
    run: (a: { invert: boolean }) => void s().setPreference('invertColor', { type: 'set', value: a.invert }),
  },

  'prefs.scaleUp': {
    title: 'Make the interface bigger',
    keywords: [...SCALE_WORDS, 'zoom in', 'larger'],
    enabled: () => canScale('increase'),
    run: () => void scale(nudge('increase')),
  },
  'prefs.scaleDown': {
    title: 'Make the interface smaller',
    keywords: [...SCALE_WORDS, 'zoom out'],
    enabled: () => canScale('decrease'),
    run: () => void scale(nudge('decrease')),
  },
  'prefs.scaleReset': {
    title: 'Interface back to 100%',
    keywords: [...SCALE_WORDS, 'actual size', 'reset'],
    enabled: () => uiScale().now !== uiScale().byDefault,
    run: () => void scale({ type: 'reset' }),
  },

  'keymap.open': { title: 'Change keys…', run: () => s().openRemap() },
  'keymap.next': { title: 'Next action', run: () => s().moveRemap(1) },
  'keymap.previous': { title: 'Previous action', run: () => s().moveRemap(-1) },
  'keymap.change': { title: 'Change its key', run: () => s().changeKey() },
  'keymap.reset': { title: 'Back to the preset’s key', run: () => s().resetKey() },
  'keymap.search': { title: 'Search the actions', run: () => void focusById(IDS.keymapSearch) },
  'keymap.resetAll': { title: 'Every key back to the preset’s…', run: () => s().resetAllKeys() },
  'keymap.replace': { title: 'Replace the key changes', run: () => void s().replaceKeys() },
  'keymap.export': { title: 'Export the key map…', run: () => void s().exportKeys() },
  'keymap.import': { title: 'Import a key map…', run: () => void s().importKeys() },
});
