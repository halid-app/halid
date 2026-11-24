// The import wizard (FR-IMP-01…07), a slice of the app store: what it takes
// from the folder (the backend's, as it's read: `DataState.importFolder`),
// what to do with the settings the folder already has (FR-IMP-09), the roll
// it makes or joins, its recipe, and the import's progress once the backend
// has it. Its scan setup, the film's side to the camera and the flat-field
// are the core's to hold and work out (`DataState.importView`): the steps
// change them with `changeImport`.
import { backend } from '../backend';
import type {
  FlatChoice,
  FolderListing,
  ImportPatch,
  ImportTarget,
  ImportView,
  Neighbour,
  Pick as VariantRef,
  RollId,
  RollMeta,
  ScanId,
  SettingsAnswer,
  SettingsChoice,
  Stock,
} from '../backend/contract.gen';
import { showDay, toIso } from '../domain/dates';
import { stockRecipe } from '../domain/recipes';
import { rowOf } from '../domain/rolls';
import type { NamedFormat } from '../domain/formats';
import type { Screen } from '../domain/types';
import { cycle } from '../lib/lists';
import { useData, type DataState, type ImportFolder } from './data';
import type { Overlay, OverlayHost } from './overlays';
import type { SliceHost } from './slice';
import type { useApp } from './app';

/** The import's choices, each a radio group of a step, in the page's order: what j/k move through. */
export const IMPORT_CHOICES = {
  /** A new roll, or a new scan of a roll the library has. */
  mode: ['new', 'existing'],
  /**
   * Where the flat-field comes from (FR-IMP-06): the one suggested, a file
   * picked with "Choose another file…", or none. The core holds it.
   */
  flat: ['suggested', 'file', 'none'] satisfies FlatChoice[],
} as const;

type Choice = keyof typeof IMPORT_CHOICES;

interface ImportStep {
  readonly id: string;
  /** Its name on the step rail. */
  readonly label: string;
  /** The choice its j/k move through. */
  readonly choice?: Choice;
}

export const IMPORT_STEPS = [
  { id: 'folder', label: 'Folder' },
  { id: 'roll', label: 'Roll', choice: 'mode' },
  { id: 'metadata', label: 'Metadata' },
  { id: 'setup', label: 'Scan setup', choice: 'flat' },
  { id: 'progress', label: 'Import' },
] as const satisfies readonly ImportStep[];

export type StepId = (typeof IMPORT_STEPS)[number]['id'];

/** A step's place in the import, from 0. */
export const stepIndex = (step: StepId) => IMPORT_STEPS.findIndex((s) => s.id === step);

const nextStep = (step: StepId): StepId => IMPORT_STEPS[stepIndex(step) + 1]?.id ?? step;

/** The step Back goes to: none from the first, nor once the import has started. */
export const prevStep = (step: StepId): StepId | null =>
  step === 'progress' ? null : (IMPORT_STEPS[stepIndex(step) - 1]?.id ?? null);

/** The import wizard (FR-IMP-01…07). */
export interface ImportState {
  step: StepId;
  mode: (typeof IMPORT_CHOICES.mode)[number];
  target: RollId;
  stock: Stock | null;
  format: NamedFormat;
  camera: string;
  lens: string;
  /**
   * The recipe its first variant starts with (FR-ADJ-06), by name: the one
   * last used with its stock until one is chosen, `null` for none.
   */
  recipe: 'stock' | { name: string | null };
  /** Shot dates as typed: "20 Sep 2026". */
  from: string;
  to: string;
  scanDate: string;
  /**
   * What to do with the settings the folder already has, as the person
   * answered when Continue asked (FR-IMP-09): sent with the import. Start
   * over goes on through the steps; keep imports at once.
   */
  settings: SettingsChoice | null;
  /** What the import made, once the backend has it; `adopted` when it came back with its own settings. */
  imported: { roll: RollId; scan: ScanId; adopted: boolean } | null;
}

/** The settings the folder chosen already has, as the core read them (FR-IMP-09); null for none. */
export const foundSettings = (l: FolderListing | null) => l?.settings ?? null;

/**
 * What Continue asks of the settings a folder has (FR-IMP-09), as the core
 * says: the answers they take, the main one (↵) first. None: there's
 * nothing to ask, and Continue is off.
 */
export const settingsAnswers = (l: FolderListing | null): readonly SettingsAnswer[] => l?.answers ?? [];

const data = () => useData.getState();

/** The stock the import's roll has: its own, or the roll it joins. */
const importStock = (imp: ImportState, d: Pick<DataState, 'rolls'>) =>
  imp.mode === 'new' ? imp.stock : (d.rolls[imp.target]?.stock ?? null);

/** The recipe the import will use, by name: the one chosen, or the stock's last (FR-ADJ-06). */
export function importRecipe(imp: ImportState, d: Pick<DataState, 'rolls' | 'recipes' | 'recipeByStock'>) {
  if (imp.recipe !== 'stock') return imp.recipe.name;
  return stockRecipe(importStock(imp, d), d);
}

/**
 * The folder `by` places from the one being read, or else the one on
 * show, among those beside it (FR-IMP-01): none past either end, or
 * beside a folder of another parent. Pressed twice quickly, it goes two
 * folders on before the first has been read.
 */
export function besideFolder({ reading, listing }: ImportFolder, by: number): Neighbour | null {
  const i = listing ? listing.beside.findIndex((f) => f.path === (reading?.path ?? listing.path)) : -1;
  return i < 0 ? null : (listing?.beside[i + by] ?? null);
}

/** How far the import has got (FR-IMP-04): its frames read, of all of them. */
export function importProgress(imp: ImportState, imports: DataState['imports']) {
  const p = imp.imported ? imports[imp.imported.scan] : undefined;
  return {
    done: p?.read ?? 0,
    total: p?.total ?? data().importView?.frames.length ?? 0,
    /** Its stages (FR-IMP-04): frames read, found on their captures, rendered. */
    detected: p?.detected ?? 0,
    rendered: p?.rendered ?? 0,
    /** Frames detection was unsure of (FR-GEO-01). */
    check: p?.check ?? [],
    failed: p?.failed ?? [],
    finished: !!p?.done,
  };
}

/** The choice j/k move through on the import's step, if it has one. */
export function stepChoice(imp: ImportState): Choice | null {
  const step: ImportStep = IMPORT_STEPS[stepIndex(imp.step)];
  return step.choice ?? null;
}

/** What Continue (`import.next`) does on the import's step. */
type NextAction = 'chooseFolder' | 'askSettings' | 'nextStep' | 'chooseFlatFile' | 'start' | 'finish';

export interface ImportNext {
  /** Null: nothing, while the import runs or the folder can't be imported. */
  action: NextAction | null;
  /** The button's text, and whether its key goes beside it. */
  label: string;
  keyed: boolean;
  /** A folder with settings that can't be imported: the button is off. */
  blocked: boolean;
}

/**
 * What Continue does now and says: one decision for the key and the
 * button. `folder` is the one chosen, as it's read; `view`, the import as
 * the core has it set up; `finished`, whether the import has read every
 * frame.
 */
export function importNext(
  imp: ImportState,
  folder: ImportFolder,
  view: ImportView | null,
  finished: boolean,
): ImportNext {
  const says = (action: NextAction | null, label: string, also?: Partial<ImportNext>): ImportNext => ({
    action,
    label,
    keyed: true,
    blocked: false,
    ...also,
  });
  switch (imp.step) {
    case 'folder':
      // Nothing to go on with until the folder chosen is summed up.
      if (folder.reading) return says(null, 'Reading…', { keyed: false });
      if (!folder.listing) return says('chooseFolder', 'Choose folder…', { keyed: false });
      // A folder with settings asks what to do with them first (FR-IMP-09);
      // ones that can't be imported nor moved, nothing.
      if (!folder.listing.settings) return says('nextStep', 'Continue');
      if (!settingsAnswers(folder.listing).length) return says(null, 'Continue', { blocked: true });
      return says('askSettings', 'Continue');
    case 'setup':
      return says(view?.chosen.flat === 'file' && !view.chosen.flatFile ? 'chooseFlatFile' : 'start', 'Start import');
    case 'progress':
      if (!finished) return says(null, 'Importing…', { keyed: false });
      return says('finish', imp.mode === 'new' ? 'Open roll' : 'Go to roll page');
    default:
      return says('nextStep', 'Continue');
  }
}

/**
 * A new import: nothing about the roll made up (FR-LIB-06). Its stock,
 * dates, camera and lens are the user's to give; the camera and lens
 * fields offer the library's earlier ones.
 */
export const initialImport = (mode: ImportState['mode'] = 'new', target?: RollId): ImportState => {
  const d = data();
  return {
    step: 'folder',
    mode,
    target: target ?? d.order[0] ?? '',
    stock: null,
    format: '35mm',
    camera: '',
    lens: '',
    recipe: 'stock',
    from: '',
    to: '',
    scanDate: '',
    settings: null,
    imported: null,
  };
};

/**
 * A folder summed up for the import (FR-IMP-01) sets the scan date it
 * suggests (FR-LIB-05) in its field, until it's typed otherwise. What to
 * do with its settings is asked again (FR-IMP-09).
 */
export function watchImport(app: typeof useApp) {
  useData.subscribe((d, prev) => {
    const l = d.importFolder.listing;
    if (!l || l === prev.importFolder.listing) return;
    app.getState().impSet({ scanDate: showDay(l.scanDate), settings: null });
  });
}

export interface ImportActions {
  impSet(p: Partial<ImportState>): void;
  /** The import's scan setup changed (FR-IMP-06): the core works out what follows. */
  changeImport(patch: ImportPatch): Promise<void>;
  /** The flat-field the setup step shows, checked against the folder (FR-LENS-03). */
  checkImportFlat(): Promise<void>;
  /**
   * Sum up a folder to import (FR-IMP-02). Its files are read in the
   * background, the folder step saying how far it has got; one asked for
   * meanwhile is read instead.
   */
  readFolder(path: string): Promise<void>;
  /** ← and →: the folder `by` places beside the one on show (FR-IMP-01). */
  stepFolder(by: number): void;
  /** The folder picker, opened beside the folder on show if there is one. */
  chooseFolder(): Promise<void>;
  /** "Choose another file…": a flat-field from anywhere. */
  chooseFlatFile(): Promise<void>;
  /** The film's other side to the camera (FR-GEO-03). */
  impFlipSide(): void;
  /** A folder dropped on the window starts an import (FR-IMP-01). */
  dropFolder(path: string): Promise<void>;
  impNext(): Promise<void>;
  impPrev(): void;
  /** j/k: the step's choice moved by `by`, round its options. */
  impChoose(by: number): void;
  /** What to do with the folder's settings, as asked (FR-IMP-09): an answer they take. */
  answerSettings(answer: SettingsAnswer): Promise<void>;
}

export interface ImportHost
  extends
    SliceHost<{ imp: ImportState; screen: Screen; overlay: Overlay }, { imp: ImportState }>,
    OverlayHost<'importSettings', object> {
  /** Import, from the start. */
  goImport(): void;
  openVariant(roll: RollId, ref: VariantRef, frame?: number): Promise<void>;
  /** The roll page, with `row` selected. */
  openRoll(roll: RollId, row: VariantRef): void;
  /** A new variant from auto of the roll page's selected scan. */
  newVariant(): Promise<void>;
}

export function importActions(host: ImportHost): ImportActions {
  const impSet = (p: Partial<ImportState>) => host.set({ imp: { ...host.state().imp, ...p } });
  const changeImport = async (patch: ImportPatch) => void (await host.send({ type: 'changeImport', patch }));
  const view = () => data().importView;

  const readFolder = async (path: string) => {
    // Another folder, dropped on the window while the last one's question was open, asks its own (FR-IMP-09).
    if (host.state().overlay === 'importSettings') host.close();
    await host.send({ type: 'scanFolder', path });
  };

  const chooseFolder = async () => {
    // Another: the picker opens beside the folder on show, among its neighbours.
    const { reading, listing } = data().importFolder;
    const near = reading?.path ?? listing?.path;
    const path = await backend().platform.chooseFolder(near ? { near } : undefined);
    if (path) await readFolder(path);
  };

  const chooseFlatFile = async () => {
    const path = await backend().platform.chooseRaw(data().catalog.rawExtensions);
    if (path) await changeImport({ flatFile: path });
  };

  const newRoll = (im: ImportState): RollMeta => ({
    id: '',
    name: '',
    stock: im.stock,
    format: im.format,
    shot: { start: toIso(im.from) ?? undefined, end: toIso(im.to) ?? undefined },
    camera: im.camera,
    lens: im.lens,
    notes: '',
  });

  const startImport = async () => {
    const im = host.state().imp;
    const { listing } = data().importFolder;
    if (!listing) return;
    const target: ImportTarget =
      im.mode === 'new' ? { type: 'newRoll', meta: newRoll(im) } : { type: 'existingRoll', roll: im.target };
    const v = view();
    impSet({ step: 'progress' });
    const reply = await host.send({
      type: 'importScan',
      path: listing.path,
      target,
      setup: v && { name: v.setup, flat: v.flat, mirrored: v.mirrored },
      recipe: importRecipe(im, data()),
      scanDate: toIso(im.scanDate),
      settings: im.settings,
    });
    if (reply?.type !== 'imported') {
      impSet({ step: 'setup' });
      return;
    }
    impSet({ imported: { roll: reply.roll, scan: reply.scan, adopted: false } });
  };

  /**
   * The folder imported with its own settings (FR-LIB-12): its scan
   * and its roll come back as they were, so the other steps don't apply.
   */
  const adopt = async () => {
    const im = host.state().imp;
    const { listing } = data().importFolder;
    if (!listing) return;
    impSet({ step: 'progress' });
    const reply = await host.send({
      type: 'importScan',
      path: listing.path,
      target: { type: 'newRoll', meta: newRoll(im) },
      setup: null,
      recipe: null,
      scanDate: null,
      settings: 'keep',
    });
    if (reply?.type !== 'imported') {
      impSet({ step: 'folder' });
      return;
    }
    impSet({ imported: { roll: reply.roll, scan: reply.scan, adopted: true } });
  };

  const finishImport = async () => {
    const { imp } = host.state();
    if (!imp.imported) return;
    const { roll, scan, adopted } = imp.imported;
    if (adopted) {
      host.openRoll(roll, rowOf(data().rolls, roll, scan));
      host.toast(`${data().rolls[roll]?.name ?? 'The roll'} is back, with its settings`);
      return;
    }
    const ref = { scan, variant: 'default' };
    if (imp.mode === 'new') {
      await host.openVariant(roll, ref, 0);
    } else {
      host.openRoll(imp.target, ref);
      host.toast('New scan added');
    }
  };

  /** The roll page of the library scan the folder is. */
  const openFoundRoll = () => {
    const found = foundSettings(data().importFolder.listing);
    if (found?.type !== 'inLibrary') return;
    host.openRoll(found.roll, rowOf(data().rolls, found.roll, found.scan));
  };

  const answers: Record<SettingsAnswer, () => unknown> = {
    keep: adopt,
    // On through the steps: the settings are set aside when the import starts.
    startOver: () => impSet({ settings: 'startOver', step: nextStep('folder') }),
    openRoll: openFoundRoll,
    newVariant: () => {
      openFoundRoll();
      return host.newVariant();
    },
  };

  const next: Record<NextAction, () => unknown> = {
    chooseFolder,
    askSettings: () => host.open('importSettings'),
    nextStep: () => impSet({ step: nextStep(host.state().imp.step) }),
    chooseFlatFile,
    start: startImport,
    finish: finishImport,
  };

  return {
    impSet,
    changeImport,
    async checkImportFlat() {
      await host.send({ type: 'checkImportFlat' });
    },
    readFolder,
    stepFolder(by) {
      const to = besideFolder(data().importFolder, by);
      if (to) void readFolder(to.path);
    },
    chooseFolder,
    chooseFlatFile,
    impFlipSide() {
      void changeImport({ mirrored: !view()?.mirrored });
    },
    async dropFolder(path) {
      const s = host.state();
      if (s.screen === 'import' && s.imp.step === 'progress') {
        // Not while an import is under way; after one, a new import.
        if (!importProgress(s.imp, data().imports).finished) return;
        host.goImport();
      } else if (s.screen === 'import') impSet({ step: 'folder' });
      else host.goImport();
      await readFolder(path);
    },
    async impNext() {
      const im = host.state().imp;
      const { action } = importNext(im, data().importFolder, view(), importProgress(im, data().imports).finished);
      if (action) await next[action]();
    },
    impPrev() {
      const prev = prevStep(host.state().imp.step);
      if (prev) impSet({ step: prev });
    },
    impChoose(by) {
      const im = host.state().imp;
      switch (stepChoice(im)) {
        case 'mode':
          return impSet({ mode: cycle(IMPORT_CHOICES.mode, im.mode, by) });
        case 'flat':
          return void changeImport({ flat: cycle(IMPORT_CHOICES.flat, view()?.chosen.flat ?? 'suggested', by) });
        case null:
          return;
      }
    },
    async answerSettings(answer) {
      if (!settingsAnswers(data().importFolder.listing).includes(answer)) return;
      host.close();
      await answers[answer]();
    },
  };
}
