// The import wizard (FR-IMP-01…07), a slice of the app store: the folder
// and what it holds, the settings it already has, the roll it makes
// or joins, its recipe, the scan setup and its flat-field, and the import's
// progress once the backend has it.
import { backend } from '../backend';
import type {
  FolderListing,
  ImportTarget,
  Neighbour,
  Pick as VariantRef,
  RollId,
  RollMeta,
  ScanBrief,
  ScanId,
  ScanSetup,
  StateProblem,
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
import type { SliceHost } from './slice';

/** The import's choices, each a radio group of a step, in the page's order: what j/k move through. */
export const IMPORT_CHOICES = {
  /** A folder with a scan's settings: imported with them, or as new, the settings set aside. */
  existing: ['keep', 'startOver'],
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
  { id: 'folder', label: 'Folder', choice: 'existing' },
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
  /** The folder being read, the latest asked for: what ← and → step on from. */
  reading: string | null;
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
  existing: (typeof IMPORT_CHOICES.existing)[number];
  /** What the import made, once the backend has it; `adopted` when it came back with its own settings. */
  imported: { roll: RollId; scan: ScanId; adopted: boolean } | null;
}

/** What a folder to import already has of Halid's settings (FR-LIB-12), as the folder step tells it. */
export type FoundSettings =
  | { kind: 'none' }
  /** A scan's, not in the library: imported with them, or as new. */
  | { kind: 'saved'; brief: ScanBrief }
  /** A scan the library has: the one to work on. */
  | { kind: 'inLibrary'; roll: RollId; brief: ScanBrief }
  /** Damaged with no good copy: only imported as new, the settings set aside. */
  | { kind: 'damaged'; problem: StateProblem }
  /** Saved by a newer version, or unreadable: it can't be imported. */
  | { kind: 'blocked'; problem: StateProblem };

export function foundSettings(l: FolderListing | null, rolls: DataState['rolls']): FoundSettings {
  const s = l?.settings;
  if (!s) return { kind: 'none' };
  if (s.type === 'unreadable')
    return s.problem.type === 'damaged'
      ? { kind: 'damaged', problem: s.problem }
      : { kind: 'blocked', problem: s.problem };
  const roll = findScan(rolls, s.scan.scan)?.roll;
  return roll ? { kind: 'inLibrary', roll: roll.id, brief: s.scan } : { kind: 'saved', brief: s.scan };
}

const data = () => useData.getState();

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

/**
 * The folder `by` places from the one on show, or being read, among those
 * beside it (FR-IMP-01): none past either end, or beside a folder of
 * another parent.
 */
export function besideFolder(imp: ImportState, by: number): Neighbour | null {
  const l = imp.listing;
  const i = l ? l.beside.findIndex((f) => f.path === (imp.reading ?? l.path)) : -1;
  return i < 0 ? null : (l?.beside[i + by] ?? null);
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

/** The choice j/k move through on the import's step, if it has one: the folder's only when it has a scan's settings. */
export function stepChoice(imp: ImportState, found: FoundSettings['kind']): Choice | null {
  const step: ImportStep = IMPORT_STEPS[stepIndex(imp.step)];
  return step.choice && (imp.step !== 'folder' || found === 'saved') ? step.choice : null;
}

/** What Continue (`import.next`) does on the import's step. */
type NextAction = 'chooseFolder' | 'adopt' | 'nextStep' | 'chooseFlatFile' | 'start' | 'finish';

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
 * button. `found` is what the folder has of Halid's settings; `finished`,
 * whether the import has read every frame.
 */
export function importNext(imp: ImportState, found: FoundSettings['kind'], finished: boolean): ImportNext {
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
      // A folder with settings: imported with them at once, or not at all.
      if (found === 'inLibrary' || found === 'blocked') return says(null, 'Continue', { blocked: true });
      if (found === 'saved' && imp.existing === 'keep') return says('adopt', 'Import with its settings');
      return says('nextStep', 'Continue');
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
    reading: null,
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
    existing: 'keep',
    imported: null,
  };
};

export interface ImportActions {
  impSet(p: Partial<ImportState>): void;
  /**
   * Sum up a folder to import (FR-IMP-02); its capture time is the scan
   * date (FR-LIB-05). One at a time: asked for while one is read, only the
   * latest is read next, and shown.
   */
  readFolder(path: string): Promise<void>;
  /** ← and →: the folder `by` places beside the one on show (FR-IMP-01). */
  stepFolder(by: number): void;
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
}

export interface ImportHost extends SliceHost<{ imp: ImportState; screen: Screen }, { imp: ImportState }> {
  /** Import, from the start. */
  goImport(): void;
  openVariant(roll: RollId, ref: VariantRef, frame?: number): Promise<void>;
  /** The roll page, with `row` selected. */
  openRoll(roll: RollId, row: VariantRef): void;
}

export function importActions(host: ImportHost): ImportActions {
  const impSet = (p: Partial<ImportState>) => host.set({ imp: { ...host.state().imp, ...p } });

  const show = (listing: FolderListing) => {
    const first = listing.captured?.first;
    impSet({
      listing,
      scanDate: first ? showTime(first)[0] : '',
      flat: 'suggested',
      flatFile: null,
      existing: 'keep',
    });
  };

  // A read takes about 0.1 s a roll, more on a slow drive: holding ← or →
  // mustn't queue them up.
  let reading: Promise<void> | null = null;
  const readFolder = (path: string) => {
    impSet({ reading: path });
    reading ??= (async () => {
      try {
        for (let folder = host.state().imp.reading; folder;) {
          const reply = await host.send({ type: 'scanFolder', path: folder });
          // A newer folder asked for meanwhile is read instead; a new import, none.
          const latest = host.state().imp.reading;
          if (latest !== folder) {
            folder = latest;
            continue;
          }
          impSet({ reading: null });
          if (reply?.type === 'folder') show(reply.listing);
          folder = null;
        }
      } finally {
        reading = null;
      }
    })();
    return reading;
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
    // A folder with settings got this far to start over: they're set aside first.
    const found = foundSettings(im.listing, data().rolls).kind;
    impSet({ step: 'progress' });
    const reply = await host.send({
      type: 'importScan',
      path: im.listing.path,
      target,
      setup: { name: im.setup, flat: chosenFlat(im, data().setups) },
      recipe: importRecipe(im, data()),
      scanDate: toIso(im.scanDate),
      startOver: found === 'saved' || found === 'damaged',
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
      startOver: false,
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
      // Back on its roll page, its pick or its first variant selected.
      const r = data().rolls[roll];
      const first = findScan(data().rolls, scan)?.entry.summary?.variants[0]?.id ?? 'default';
      host.openRoll(roll, r?.pick?.scan === scan ? r.pick : { scan, variant: first });
      host.toast(`${r?.name ?? 'The roll'} is back, with its settings`);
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

  const found = (im: ImportState) => foundSettings(im.listing, data().rolls).kind;

  const next: Record<NextAction, () => unknown> = {
    chooseFolder,
    adopt,
    nextStep: () => impSet({ step: nextStep(host.state().imp.step) }),
    chooseFlatFile,
    start: startImport,
    finish: finishImport,
  };

  return {
    impSet,
    readFolder,
    stepFolder(by) {
      const to = besideFolder(host.state().imp, by);
      if (to) void readFolder(to.path);
    },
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
      const { action } = importNext(im, found(im), importProgress(im, data().imports).finished);
      if (action) await next[action]();
    },
    impPrev() {
      const prev = prevStep(host.state().imp.step);
      if (prev) impSet({ step: prev });
    },
    impChoose(by) {
      const im = host.state().imp;
      const choice = stepChoice(im, found(im));
      if (choice) impSet({ [choice]: cycle(IMPORT_CHOICES[choice], im[choice], by) });
    },
  };
}
