// Roll page and import commands.
import { useApp } from '../store/app';
import { focusById, IDS } from '../store/dom';
import { defineCommands } from './define';

const s = () => useApp.getState();

const FLAT_CHOICES = ['auto', 'pick', 'none'] as const;

/** Roll-page commands run from elsewhere (the palette) open the roll page first. */
const onRollPage = (fn: () => void) => {
  if (s().screen !== 'roll') s().openRoll(s().rollId);
  fn();
};

/** Import: j/k choose between the options of the current step. */
const choose = (direction: 1 | -1) => {
  const im = s().imp;
  if (im.step === 1) s().impSet({ mode: im.mode === 'new' ? 'existing' : 'new' });
  else s().impSet({ flat: FLAT_CHOICES[(FLAT_CHOICES.indexOf(im.flat) + direction + 3) % 3] });
};

export const rollCommands = defineCommands({
  'roll.up': { title: 'Previous scan or variant', run: () => s().moveRow(-1) },
  'roll.down': { title: 'Next scan or variant', run: () => s().moveRow(1) },
  'roll.openVariant': { title: 'Open the selected variant', run: () => s().openSelVariant() },
  'roll.setPick': { title: 'Set as pick', run: () => s().setPick() },
  'roll.newVariant': { title: 'New variant', run: () => onRollPage(() => s().newVariant()) },
  'roll.deleteVariant': { title: 'Delete variant…', run: () => onRollPage(() => s().askDelVar()) },
  'roll.editFields': { title: 'Edit roll fields', run: () => void focusById(IDS.rollName) },
  'roll.newScan': { title: 'New scan of this roll…', run: () => s().goImport('existing', s().rollId) },
  'roll.edit': {
    title: 'Edit roll',
    run: (a: { id: string }) => {
      s().openRoll(a.id);
      focusById(IDS.rollName, 50);
    },
  },
  'roll.remove': {
    title: 'Remove from library…',
    run: (a: { id: string }) => {
      s().openRoll(a.id);
      s().setOverlay('remove');
    },
  },
  'roll.locate': { title: 'Locate drive…', run: (a: { id: string }) => s().locate(a.id) },

  'import.next': { title: 'Continue', run: () => s().impNext() },
  'import.back': {
    title: 'Previous step',
    enabled: () => s().imp.step > 0 && s().imp.step < 4,
    run: () => s().impPrev(),
  },
  'import.choosePrevious': {
    title: 'Previous option',
    enabled: () => s().imp.step === 1 || s().imp.step === 3,
    run: () => choose(-1),
  },
  'import.chooseNext': {
    title: 'Next option',
    enabled: () => s().imp.step === 1 || s().imp.step === 3,
    run: () => choose(1),
  },
});
