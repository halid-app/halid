// The import wizard (FR-IMP-01…07), a slice of the app store: the folder
// and what it holds, what to do with the settings it already has (FR-IMP-09),
// the roll it makes or joins, its recipe, the scan setup and its flat-field,
// and the import's progress once the backend has it.
import { backend } from '../backend';
import type {
  FolderListing,
  FoundSettings,
  ImportTarget,
  Pick as VariantRef,
  RollId,
  RollMeta,
  ScanId,
  ScanSetup,
  SettingsChoice,
  Stock,
} from '../backend/contract.gen';
import { showTime, toIso } from '../domain/dates';
import { stockRecipe } from '../domain/recipes';
import { findScan } from '../domain/rolls';
import type { NamedFormat } from '../domain/formats';
import type { Screen } from '../domain/types';
import { cycle } from '../lib/lists';
import { fileIn } from '../lib/paths';
import { useData, type DataState } from './data';
import type { Overlay, OverlayHost } from './overlays';
import type { SliceHost } from './slice';

/** The import's choices, each a radio group of a step, in the page's order: what j/k move through. */
export const IMPORT_CHOICES = {
  /** A new roll, or a new scan of a roll the library has. */
  mode: ['new', 'existing'],
  /**
   * Where the flat-field comes from (FR-IMP-06): the one suggested
   * (`suggestedFlat`), a file picked with "Choose another file…", or none.
   */
  flat: ['suggested', 'file', 'none'],
} as const;

type Choice = keyof typeof IMPORT_CHOICES;
export type FlatChoice = (typeof IMPORT_CHOICES.flat)[number];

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
  listing: FolderListing | null;
  mode: (typeof IMPORT_CHOICES.mode)[number];
  target: RollId;
  flat: FlatChoice;
  /** The file "Choose another file…" picked. */
  flatFile: string | null;
  stock: Stock | null;
  format: NamedFormat;
  camera: string;
  lens: string;
  /** The scan setup's name: the last used setup's to start with. */
  setup: string;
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

/** The settings the folder already has, as the core read them (FR-IMP-09); null for none. */
export const foundSettings = (imp: ImportState) => imp.listing?.settings ?? null;

/** An answer to what to do with the settings a folder has: its own, or its library scan's. */
export type SettingsAnswer = 'keep' | 'startOver' | 'openRoll' | 'newVariant';

/**
 * What Continue asks of the settings a folder has, by their kind (FR-IMP-09):
 * the answers it takes, the main one (↵) first. None: there's nothing to
 * ask, and Continue is off.
 */
const SETTINGS_ANSWERS = {
  saved: ['keep', 'startOver'],
  inLibrary: ['openRoll', 'newVariant'],
  damaged: ['startOver'],
  blocked: [],
} as const satisfies Record<FoundSettings['type'], readonly SettingsAnswer[]>;

/** The answers the folder's settings take, the main one first; none without settings. */
export function settingsAnswers(imp: ImportState): readonly SettingsAnswer[] {
  const found = foundSettings(imp);
  return found ? SETTINGS_ANSWERS[found.type] : [];
}

const data = () => useData.getState();

/** A scan the library has, on its roll page: its roll's pick, if it's this scan's, or its first variant. */
function rowOf(roll: RollId, scan: ScanId): VariantRef {
  const pick = data().rolls[roll]?.pick;
  if (pick?.scan === scan) return pick;
  return { scan, variant: findScan(data().rolls, scan)?.entry.summary?.variants[0]?.id ?? 'default' };
}

/**
 * The frames an import will make, for the form: every RAW file but the
 * flat-field chosen for it, when that's in the folder. The core decides
 * at import; this only counts what it will.
 */
export const importFrames = (l: FolderListing | null, flat: string | null) =>
  l ? l.files.filter((f) => fileIn(l.path, f) !== flat).length : 0;

/**
 * The flat-field the setup step suggests: the folder's own, when one of
 * its files looks like one (FR-IMP-02), or else the named setup's.
 */
export function suggestedFlat(imp: ImportState, setups: readonly ScanSetup[]) {
  if (imp.listing?.flatField) return { path: fileIn(imp.listing.path, imp.listing.flatField), from: 'folder' as const };
  const flat = setups.find((s) => s.name === imp.setup.trim())?.flatField;
  return flat ? { path: flat, from: 'setup' as const } : null;
}

/** The stock the import's roll has: its own, or the roll it joins. */
const importStock = (imp: ImportState, d: Pick<DataState, 'rolls'>) =>
  imp.mode === 'new' ? imp.stock : (d.rolls[imp.target]?.stock ?? null);

/** The recipe the import will use, by name: the one chosen, or the stock's last (FR-ADJ-06). */
export function importRecipe(imp: ImportState, d: Pick<DataState, 'rolls' | 'recipes' | 'recipeByStock'>) {
  if (imp.recipe !== 'stock') return imp.recipe.name;
  return stockRecipe(importStock(imp, d), d);
}

/** The flat-field the import will use, if any. */
export const chosenFlat = (imp: ImportState, setups: readonly ScanSetup[]) =>
  imp.flat === 'suggested' ? (suggestedFlat(imp, setups)?.path ?? null) : imp.flat === 'file' ? imp.flatFile : null;

/** How far the import has got (FR-IMP-04): its frames read, of all of them. */
export function importProgress(imp: ImportState, imports: DataState['imports']) {
  const p = imp.imported ? imports[imp.imported.scan] : undefined;
  return {
    done: p?.read ?? 0,
    total: p?.total ?? importFrames(imp.listing, chosenFlat(imp, data().setups)),
    /** Its stages (FR-IMP-04): frames read, found on their captures, rendered. */
    detected: p?.detected ?? 0,
    rendered: p?.rendered ?? 0,
    /** Frames detection was unsure of (FR-GEO-01). */
    check: p?.check ?? [],
    failed: p?.failed ?? [],
    finished: !!p && p.read >= p.total,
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
 * button. `finished` is whether the import has read every frame.
 */
export function importNext(imp: ImportState, finished: boolean): ImportNext {
  const says = (action: NextAction | null, label: string, also?: Partial<ImportNext>): ImportNext => ({
    action,
    label,
    keyed: true,
    blocked: false,
    ...also,
  });
  switch (imp.step) {
    case 'folder':
      if (!imp.listing) return says('chooseFolder', 'Choose folder…', { keyed: false });
      // A folder with settings asks what to do with them first (FR-IMP-09);
      // ones that can't be imported nor moved, nothing.
      if (!imp.listing.settings) return says('nextStep', 'Continue');
      if (!settingsAnswers(imp).length) return says(null, 'Continue', { blocked: true });
      return says('askSettings', 'Continue');
    case 'setup':
      return says(imp.flat === 'file' && !imp.flatFile ? 'chooseFlatFile' : 'start', 'Start import');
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
    listing: null,
    mode,
    target: target ?? d.order[0] ?? '',
    flat: 'suggested',
    flatFile: null,
    stock: null,
    format: '35mm',
    camera: '',
    lens: '',
    setup: d.setups[0]?.name ?? '',
    recipe: 'stock',
    from: '',
    to: '',
    scanDate: '',
    settings: null,
    imported: null,
  };
};

export interface ImportActions {
  impSet(p: Partial<ImportState>): void;
  /** Sum up a folder to import (FR-IMP-02); its capture time is the scan date (FR-LIB-05). */
  readFolder(path: string): Promise<void>;
  /** The folder picker, opened beside the folder on show if there is one. */
  chooseFolder(): Promise<void>;
  /** "Choose another file…": a flat-field from anywhere. */
  chooseFlatFile(): Promise<void>;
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

  const readFolder = async (path: string) => {
    const reply = await host.send({ type: 'scanFolder', path });
    if (reply?.type !== 'folder') return;
    const first = reply.listing.captured?.first;
    // Another folder, dropped on the window while the last one's question was open, asks its own (FR-IMP-09).
    if (host.state().overlay === 'importSettings') host.close();
    impSet({
      listing: reply.listing,
      scanDate: first ? showTime(first)[0] : '',
      flat: 'suggested',
      flatFile: null,
      settings: null,
    });
  };

  const chooseFolder = async () => {
    // Another: the picker opens beside the folder on show, among its neighbours.
    const near = host.state().imp.listing?.path;
    const path = await backend().platform.chooseFolder(near ? { near } : undefined);
    if (path) await readFolder(path);
  };

  const chooseFlatFile = async () => {
    const path = await backend().platform.chooseRaw(data().catalog.rawExtensions);
    if (path) impSet({ flat: 'file', flatFile: path });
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
    if (!im.listing) return;
    const target: ImportTarget =
      im.mode === 'new' ? { type: 'newRoll', meta: newRoll(im) } : { type: 'existingRoll', roll: im.target };
    impSet({ step: 'progress' });
    const reply = await host.send({
      type: 'importScan',
      path: im.listing.path,
      target,
      setup: { name: im.setup, flat: chosenFlat(im, data().setups) },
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
    if (!im.listing) return;
    impSet({ step: 'progress' });
    const reply = await host.send({
      type: 'importScan',
      path: im.listing.path,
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
      host.openRoll(roll, rowOf(roll, scan));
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
    const found = foundSettings(host.state().imp);
    if (found?.type !== 'inLibrary') return;
    host.openRoll(found.roll, rowOf(found.roll, found.scan));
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
    readFolder,
    chooseFolder,
    chooseFlatFile,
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
      const { action } = importNext(im, importProgress(im, data().imports).finished);
      if (action) await next[action]();
    },
    impPrev() {
      const prev = prevStep(host.state().imp.step);
      if (prev) impSet({ step: prev });
    },
    impChoose(by) {
      const im = host.state().imp;
      const choice = stepChoice(im);
      if (choice) impSet({ [choice]: cycle(IMPORT_CHOICES[choice], im[choice], by) });
    },
    async answerSettings(answer) {
      if (!settingsAnswers(host.state().imp).includes(answer)) return;
      host.close();
      await answers[answer]();
    },
  };
}
