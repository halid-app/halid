// Roll page and import commands.
import type { RollId, ScanId } from '../backend/contract.gen';
import { useApp } from '../store/app';
import { useData } from '../store/data';
import { focusById, IDS } from '../store/dom';
import { foundSettings } from '../store/import';
import { defineCommands } from './define';

const s = () => useApp.getState();

const FLAT_CHOICES = ['suggested', 'file', 'none'] as const;

/** Roll-page commands run from elsewhere (the palette) open the roll page first. */
const onRollPage = (fn: () => void) => {
  const id = s().rollId;
  if (s().screen !== 'roll' && id) s().openRoll(id);
  fn();
};

/** The roll on show's first scan whose settings are damaged with no good copy (#224). */
const damagedScan = (): ScanId | undefined => {
  const { rolls, unreadable } = useData.getState();
  const id = s().rollId;
  const roll = id ? rolls[id] : undefined;
  return roll?.scans.find((e) => unreadable[e.id]?.type === 'damaged')?.id;
};

/** Import: the steps with options to choose between. */
const choosable = () => {
  const im = s().imp;
  return (
    im.step === 1 ||
    im.step === 3 ||
    (im.step === 0 && foundSettings(im.listing, useData.getState().rolls).kind === 'saved')
  );
};

/** Import: j/k choose between the options of the current step. */
const choose = (direction: 1 | -1) => {
  const im = s().imp;
  // A folder with a scan's settings: import with them, or start over (#228).
  if (im.step === 0) {
    if (foundSettings(im.listing, useData.getState().rolls).kind === 'saved')
      s().impSet({ existing: im.existing === 'keep' ? 'startOver' : 'keep' });
    return;
  }
  if (im.step === 1) s().impSet({ mode: im.mode === 'new' ? 'existing' : 'new' });
  else s().impSet({ flat: FLAT_CHOICES[(FLAT_CHOICES.indexOf(im.flat) + direction + 3) % 3] });
};

export const rollCommands = defineCommands({
  'roll.up': { title: 'Previous scan or variant', run: () => s().moveRow(-1) },
  'roll.down': { title: 'Next scan or variant', run: () => s().moveRow(1) },
  'roll.openVariant': { title: 'Open the selected variant', run: () => s().openSelVariant() },
  'roll.setPick': { title: 'Set as pick', run: () => void s().setPick() },
  // FR-VER-02: a duplicate of the selected variant, or one from auto.
  'roll.newVariant': { title: 'Duplicate variant', run: () => onRollPage(() => void s().newVariant('duplicate')) },
  'roll.newVariantFromAuto': {
    title: 'New variant from auto',
    run: () => onRollPage(() => void s().newVariant('auto')),
  },
  'roll.deleteVariant': { title: 'Delete variant…', run: () => onRollPage(() => s().askDelVar()) },
  'roll.rename': { title: 'Rename the variant', run: () => onRollPage(() => s().startRename()) },
  'rename.commit': { title: 'Save the name', run: () => void s().commitRename() },
  'rename.cancel': { title: 'Keep the old name', run: () => s().cancelRename() },
  'roll.removeScan': { title: 'Remove the scan from the library…', run: () => onRollPage(() => s().askRemoveScan()) },
  'removeScan.confirm': { title: 'Remove from library', run: () => void s().removeScan() },
  // #224: a scan of the roll whose settings are damaged with no good copy.
  'roll.startOver': {
    title: 'Start the damaged scan over…',
    enabled: () => !!damagedScan(),
    run: () =>
      onRollPage(() => {
        const scan = damagedScan();
        if (scan) s().askStartOver(scan);
      }),
  },
  'startOver.confirm': { title: 'Start over', run: () => void s().startOver() },
  'roll.revealSettings': {
    title: 'Show the damaged settings in the folder',
    enabled: () => !!damagedScan(),
    run: () => {
      const scan = damagedScan();
      if (scan) void s().revealSettings(scan);
    },
  },
  // Review and Edit: a copy of the variant on show, to work on.
  'variant.duplicateOpen': { title: 'Duplicate variant', run: () => void s().duplicateOpen() },
  'roll.editFields': { title: 'Edit roll fields', run: () => void focusById(IDS.rollName) },
  'roll.newScan': { title: 'New scan of this roll…', run: () => s().goImport('existing', s().rollId ?? undefined) },
  'roll.edit': {
    title: 'Edit roll',
    run: (a: { id: RollId }) => {
      s().openRoll(a.id);
      focusById(IDS.rollName, 50);
    },
  },
  'roll.remove': {
    title: 'Remove from library…',
    run: (a: { id: RollId }) => {
      s().openRoll(a.id);
      s().setOverlay('remove');
    },
  },
  'roll.locate': { title: 'Locate drive…', run: (a: { id: RollId }) => void s().locate(a.id) },
  // FR-LIB-11: what "Locate…" found.
  'relink.ok': { title: 'OK', run: () => s().setOverlay(null) },
  'relink.another': { title: 'Choose another folder…', run: () => void s().locateAgain() },
  'relink.importInstead': { title: 'Import as a new scan instead', run: () => s().importInstead() },

  'import.next': { title: 'Continue', run: () => void s().impNext() },
  'import.back': {
    title: 'Previous step',
    enabled: () => s().imp.step > 0 && s().imp.step < 4,
    run: () => s().impPrev(),
  },
  'import.choosePrevious': { title: 'Previous option', enabled: () => choosable(), run: () => choose(-1) },
  'import.chooseNext': { title: 'Next option', enabled: () => choosable(), run: () => choose(1) },
});
