// Roll page and import commands.
import type { RollId, ScanId, SettingsAnswer } from '../backend/contract.gen';
import { curRoll, useApp } from '../store/app';
import { useData } from '../store/data';
import { focusById, focusedChoice, IDS } from '../store/dom';
import { REVEAL } from '../domain/exportJobs';
import { besideFolder, fastImport, prevStep, settingsAnswers, stepChoice } from '../store/import';
import { defineCommands } from './define';

const s = () => useApp.getState();

/** Roll-page commands run from elsewhere (the palette) open the page of the roll on show first. */
const onRollPage = (fn: () => void) => {
  const id = curRoll(s())?.id;
  if (s().screen !== 'roll' && id) s().openRoll(id);
  fn();
};

/** The roll on show's first scan whose settings are damaged with no good copy. */
const damagedScan = (): ScanId | undefined => {
  const { unreadable } = useData.getState();
  return curRoll(s())?.scans.find((e) => unreadable[e.id]?.type === 'damaged')?.id;
};

const conversionControl = () =>
  [...document.querySelectorAll<HTMLElement>('[data-component="RollConversion"] [data-ctl]')].find(
    (el) => el.tabIndex >= 0,
  );

const choosable = () => !!(focusedChoice() ?? stepChoice(s().imp));

const listed = () => useData.getState().importFolder.listing;

const fast = () => fastImport(s().imp, useData.getState());

const answering = (answer: SettingsAnswer) => ({
  enabled: () => settingsAnswers(listed()).includes(answer),
  run: () => void s().answerSettings(answer),
});

export const rollCommands = defineCommands({
  'roll.up': { title: 'Previous scan or variant', run: () => s().moveRow(-1) },
  'roll.down': { title: 'Next scan or variant', run: () => s().moveRow(1) },
  'roll.openVariant': { title: 'Open the selected variant', run: () => s().openSelVariant() },
  'roll.setPick': { title: 'Set as pick', run: () => void s().setPick() },
  'roll.newVariant': {
    title: 'Duplicate the selected variant',
    run: () => onRollPage(() => void s().newVariant('duplicate')),
  },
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
  // FR-DATA-08: settings start over set aside, back in the selected scan's place.
  'roll.bringBack': {
    title: 'Bring back the scan’s earlier settings…',
    enabled: () => !!s().rowSel,
    // `name`: those set aside under it; without, the newest.
    run: (a?: { name: string }) =>
      onRollPage(() => {
        const scan = s().rowSel?.scan;
        if (scan) void s().askBringBack(scan, a?.name);
      }),
  },
  'bringBack.confirm': { title: 'Bring back', run: () => void s().bringBack() },
  'roll.revealSettings': {
    title: 'Show the damaged settings in the folder',
    keywords: [REVEAL],
    enabled: () => !!damagedScan(),
    run: () => {
      const scan = damagedScan();
      if (scan) void s().revealSettings(scan);
    },
  },
  // Review and Edit: a copy of the variant on show, to work on.
  'variant.duplicateOpen': { title: 'Duplicate variant', run: () => void s().duplicateOpen() },
  'roll.editFields': { title: 'Edit roll fields', run: () => void focusById(IDS.rollName) },
  'roll.focusConversion': {
    title: 'Into the variant’s conversion settings',
    enabled: () => !!conversionControl(),
    run: () => conversionControl()?.focus(),
  },
  'roll.newScan': { title: 'New scan of this roll…', run: () => s().goImport('existing') },
  'roll.edit': {
    title: 'Edit roll',
    run: (a: { id: RollId }) => {
      s().openRoll(a.id);
      focusById(IDS.rollName, 50);
    },
  },
  'roll.remove': { title: 'Remove from library…', run: (a: { id: RollId }) => s().askRemove(a.id) },
  // `scan`: that one of the roll's offline scans; without, the first.
  'roll.locate': {
    title: 'Locate folder…',
    run: (a: { id: RollId; scan?: ScanId }) => void s().locate(a.id, a.scan),
  },
  // FR-LIB-11: what "Locate…" found.
  'relink.ok': { title: 'OK', run: () => s().closeOverlay() },
  'relink.another': { title: 'Choose another folder…', run: () => void s().locateAgain() },
  'relink.importInstead': { title: 'Import as a new scan instead', run: () => s().importInstead() },

  'import.next': { title: 'Continue', run: () => void s().impNext() },
  // Another folder, once its contents show that it's not the roll (FR-IMP-01).
  'import.chooseFolder': {
    title: 'Choose a folder…',
    enabled: () => s().imp.step === 'folder',
    run: () => void s().chooseFolder(),
  },
  'import.previousFolder': {
    title: 'Previous folder',
    enabled: () => s().imp.step === 'folder' && !!besideFolder(useData.getState().importFolder, -1),
    run: () => s().stepFolder(-1),
  },
  'import.nextFolder': {
    title: 'Next folder',
    enabled: () => s().imp.step === 'folder' && !!besideFolder(useData.getState().importFolder, 1),
    run: () => s().stepFolder(1),
  },
  'import.back': {
    title: 'Previous step',
    enabled: () => !!prevStep(s().imp.step),
    run: () => s().impPrev(),
  },
  // The film's other side to the camera (FR-GEO-03): its key is a frame's flip's.
  'import.flipSide': {
    title: 'Other side of the film to the camera',
    enabled: () => s().imp.step === 'setup' || fast(),
    run: () => s().impFlipSide(),
  },
  // Which way up the roll went in (FR-GEO-12), on the folder step beside its frames; Edit's ⇧] turns one imported.
  'import.turnUpsideDown': {
    title: 'Other way up: every frame turned 180°',
    enabled: () => s().imp.step === 'folder' && !!listed(),
    run: () => s().impTurn(),
  },
  // FR-IMP-11: a repeat roll's setup is a line on the folder step; its step changes it.
  'import.changeSetup': {
    title: 'Change the import’s scan setup…',
    enabled: fast,
    run: () => s().impChangeSetup(),
  },
  'import.choosePrevious': { title: 'Previous option', enabled: () => choosable(), run: () => s().impChoose(-1) },
  'import.chooseNext': { title: 'Next option', enabled: () => choosable(), run: () => s().impChoose(1) },
  // The ways out of a flat-field the check found fault with (FR-IMP-06).
  'import.chooseFlatFile': {
    title: 'Choose another flat-field file…',
    enabled: () => s().imp.step === 'setup',
    run: () => void s().chooseFlatFile(),
  },
  'import.withoutFlat': {
    title: 'Import without a flat-field',
    enabled: () => s().imp.step === 'setup',
    run: () => s().impWithoutFlat(),
  },
  // FR-IMP-09: ↵ gives the main answer, the dialog's highlighted button.
  'importSettings.main': {
    title: 'The highlighted answer',
    enabled: () => settingsAnswers(listed()).length > 0,
    run: () => void s().answerSettings(settingsAnswers(listed())[0]),
  },
  'importSettings.keep': { title: 'Keep its settings', ...answering('keep') },
  'importSettings.startOver': { title: 'Start over', ...answering('startOver') },
  'importSettings.openRoll': { title: 'Open its roll page', ...answering('openRoll') },
  'importSettings.newVariant': { title: 'New variant from auto', ...answering('newVariant') },
});
