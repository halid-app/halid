// The import wizard (FR-IMP-01…07); its scan setup, film side and flat-field are the core's (`DataState.importView`).
import { backend, CommandFailure } from '../backend';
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
import { dayForm, showDay, toIso, unreadDay } from '../domain/dates';
import { stockRecipe } from '../domain/recipes';
import { rowOf } from '../domain/rolls';
import { formatOptions, isNamed, type NamedFormat } from '../domain/formats';
import type { Screen } from '../domain/types';
import { cycle } from '../lib/lists';
import { useData, type DataState, type ImportFolder } from './data';
import { blurActive, focusedChoice } from './dom';
import { errorText } from './messages';
import type { Overlay, OverlayHost } from './overlays';
import type { SliceHost } from './slice';
import type { useApp } from './app';

/** The import's choices, each a radio group of a step, in the page's order: what j/k and the arrows move through. */
export const IMPORT_CHOICES = {
  /** Which way up the roll went in (FR-GEO-12): upside down, its scan starts turned 180°. */
  turn: [false, true],
  /** A new roll, or a new scan of a roll the library has. */
  mode: ['new', 'existing'],
  /** The film's side to the camera (FR-GEO-03): the emulsion side's frames are flipped back. */
  side: [false, true],
  /** Where the flat-field comes from (FR-IMP-06); the core holds it. */
  flat: ['suggested', 'file', 'none'] satisfies FlatChoice[],
} as const;

type StepChoice = keyof typeof IMPORT_CHOICES;

/** What the arrows move while its group has focus: a step's choice, or the metadata's Format. */
type Choice = StepChoice | 'format';

const isChoice = (s: string | null | undefined): s is Choice => !!s && (s in IMPORT_CHOICES || s === 'format');

/** A scan of an existing roll needs one; with no flat-field found, the first card would be a second "none". */
export function choiceOptions<C extends StepChoice>(
  choice: C,
  d: Pick<DataState, 'order' | 'importView'>,
): readonly (typeof IMPORT_CHOICES)[C][number][] {
  const all: readonly (typeof IMPORT_CHOICES)[StepChoice][number][] = IMPORT_CHOICES[choice];
  const offered = (o: (typeof all)[number]) =>
    (o !== 'existing' || d.order.length > 0) && (o !== 'suggested' || !!d.importView?.suggested);
  return all.filter(offered) as (typeof IMPORT_CHOICES)[C][number][];
}

/** The flat-field choice as its cards show it: the suggested one, when there's none, is none. */
export const shownFlat = (view: ImportView | null): FlatChoice => {
  const flat = view?.chosen.flat ?? 'suggested';
  return flat === 'suggested' && !view?.suggested ? 'none' : flat;
};

interface ImportStep {
  readonly id: string;
  /** Its name on the step rail. */
  readonly label: string;
  readonly choice?: StepChoice;
}

export const IMPORT_STEPS = [
  { id: 'folder', label: 'Folder' },
  { id: 'roll', label: 'Roll', choice: 'mode' },
  { id: 'metadata', label: 'Metadata' },
  { id: 'setup', label: 'Scan setup', choice: 'flat' },
  { id: 'progress', label: 'Import' },
] as const satisfies readonly ImportStep[];

export type StepId = (typeof IMPORT_STEPS)[number]['id'];

export const stepIndex = (step: StepId) => IMPORT_STEPS.findIndex((s) => s.id === step);

const nextStep = (step: StepId): StepId => IMPORT_STEPS[stepIndex(step) + 1]?.id ?? step;

/** The step Back goes to: none from the first, nor once the import has started. */
export const prevStep = (step: StepId): StepId | null =>
  step === 'progress' ? null : (IMPORT_STEPS[stepIndex(step) - 1]?.id ?? null);

export interface ImportState {
  step: StepId;
  mode: (typeof IMPORT_CHOICES.mode)[number];
  target: RollId;
  /** A new roll's name as typed; empty, the core names it (FR-LIB-06). */
  name: string;
  stock: Stock | null;
  /** As chosen; `null` until then: the one the core starts a new roll with (`importFormat`). */
  format: NamedFormat | null;
  camera: string;
  lens: string;
  /** By name: the one last used with its stock until one is chosen, `null` for none (FR-ADJ-06). */
  recipe: 'stock' | { name: string | null };
  /** Shot dates as typed: "20 Sep 2026". */
  from: string;
  to: string;
  scanDate: string;
  /** The answer to the folder's question (FR-IMP-09), sent with the import. */
  settings: SettingsChoice | null;
  /** The folder chosen with the picker or dropped, not stepped to: once it's read, its question opens (FR-IMP-09). */
  askWhenRead: string | null;
  /** The roll went in upside down (FR-GEO-12): this roll's alone, not the setup's. */
  upsideDown: boolean;
  /** The folder last chosen had no RAW files of its own: its scans can be looked for instead (FR-LIB-15). */
  empty: string | null;
  /** What the import made, once the backend has it; `adopted` when it came back with its own settings. */
  imported: { roll: RollId; scan: ScanId; adopted: boolean } | null;
}

export const foundSettings = (l: FolderListing | null) => l?.settings ?? null;

/** The import makes a new scan of the folder: it has no settings, or they're to be started over (FR-IMP-09). */
export const freshScan = (imp: Pick<ImportState, 'settings'>, l: FolderListing) =>
  !l.settings || imp.settings === 'startOver';

/** Which way up (FR-GEO-12) is asked only of a new scan: kept settings bring the scan's own turn. */
export const turnAsked = (imp: Pick<ImportState, 'step' | 'settings'>, l: FolderListing | null) =>
  imp.step === 'folder' && !!l && freshScan(imp, l);

/** The main answer (↵) first; none: nothing to ask, and Continue is off. */
export const settingsAnswers = (l: FolderListing | null): readonly SettingsAnswer[] => l?.answers ?? [];

const data = () => useData.getState();

const importStock = (imp: ImportState, d: Pick<DataState, 'rolls'>) =>
  imp.mode === 'new' ? imp.stock : (d.rolls[imp.target]?.stock ?? null);

/** The recipe the import will use, by name: the one chosen, or the stock's last (FR-ADJ-06). */
export function importRecipe(imp: ImportState, d: Pick<DataState, 'rolls' | 'recipes' | 'recipeByStock'>) {
  if (imp.recipe !== 'stock') return imp.recipe.name;
  return stockRecipe(importStock(imp, d), d);
}

/** The new roll's format: chosen, or the last roll's (FR-LIB-06). */
export const importFormat = (imp: Pick<ImportState, 'format'>, view: ImportView | null): NamedFormat =>
  imp.format ?? (view && isNamed(view.format) ? view.format : '35mm');

/** The first date typed that can't be read, by its name: no import drops one silently. */
function unreadDate(imp: ImportState): { name: string; text: string } | null {
  const dates: [string, string][] = [
    ...(imp.mode === 'new'
      ? ([
          ['start date', imp.from],
          ['end date', imp.to],
        ] as [string, string][])
      : []),
    ['scan date', imp.scanDate],
  ];
  const found = dates.find(([, text]) => unreadDay(text));
  return found ? { name: found[0], text: found[1].trim() } : null;
}

/** A repeat roll imports from the folder step (FR-IMP-11): nothing to ask of its folder, a setup of the library's chosen, a roll before it. */
export const fastImport = (imp: ImportState, d: Pick<DataState, 'importFolder' | 'importView' | 'order'>): boolean =>
  imp.step === 'folder' &&
  !!d.importFolder.listing &&
  freshScan(imp, d.importFolder.listing) &&
  !!d.importView?.copy &&
  d.order.length > 0;

/** Left, an import with a folder chosen stays as it was, for `Ctrl+I` to come back to, until it's imported. */
export function importKept(imp: ImportState, d: Pick<DataState, 'importFolder' | 'imports'>): boolean {
  if (imp.step !== 'progress') return !!(d.importFolder.listing || d.importFolder.reading);
  const p = imp.imported && d.imports[imp.imported.scan];
  return !imp.imported || (!!p && !p.done);
}

/** None past either end; pressed twice quickly, it goes two folders on before the first is read. */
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

export function stepChoice(imp: ImportState): StepChoice | null {
  const step: ImportStep = IMPORT_STEPS[stepIndex(imp.step)];
  return step.choice ?? null;
}

/** What Continue (`import.next`) does on the import's step. */
type NextAction = 'chooseFolder' | 'askSettings' | 'nextStep' | 'chooseFlatFile' | 'start' | 'finish';

export interface ImportNext {
  /** Null: nothing now, and the button is off. */
  action: NextAction | null;
  /** The button's text, and whether its key goes beside it. */
  label: string;
  keyed: boolean;
  /** Why ↵ does nothing now: said when it's pressed. */
  refusal?: string;
}

/** One decision for Continue's key and its button. */
export function importNext(
  imp: ImportState,
  d: Pick<DataState, 'importFolder' | 'importView' | 'order'>,
  finished: boolean,
): ImportNext {
  const says = (action: NextAction | null, label: string, also?: Partial<ImportNext>): ImportNext => ({
    action,
    label,
    keyed: true,
    ...also,
  });
  const { importFolder: folder, importView: view } = d;
  const date = unreadDate(imp);
  const dated = (go: ImportNext) =>
    date
      ? says(null, go.label, { refusal: `Can’t read the ${date.name} “${date.text}”: type it as ${dayForm()}` })
      : go;
  const start = () =>
    dated(
      view?.chosen.flat === 'file' && !view.chosen.flatFile
        ? says('chooseFlatFile', 'Choose file…')
        : says('start', 'Start import'),
    );
  switch (imp.step) {
    case 'folder':
      // Not held: its notices, and any question about its settings, come with the read.
      if (folder.reading)
        return says(null, 'Reading…', { keyed: false, refusal: 'Still reading the folder: continue once it’s read' });
      if (!folder.listing) return says('chooseFolder', 'Choose folder…', { keyed: false });
      if (fastImport(imp, d)) return start();
      // A folder with settings asks about them first, once (FR-IMP-09).
      if (freshScan(imp, folder.listing)) return says('nextStep', 'Continue');
      if (!settingsAnswers(folder.listing).length)
        return says(null, 'Continue', { refusal: 'This folder can’t be imported: its notice says why' });
      return says('askSettings', 'Continue');
    case 'metadata':
      return dated(says('nextStep', 'Continue'));
    case 'setup':
      return start();
    case 'progress':
      if (!finished) return says(null, 'Importing…', { keyed: false });
      return says('finish', imp.mode === 'new' ? 'Open roll' : 'Go to roll page');
    default:
      return says('nextStep', 'Continue');
  }
}

/** Nothing about the roll made up (FR-LIB-06): its stock, dates, camera and lens are the user's to give. */
export const initialImport = (mode: ImportState['mode'] = 'new', target?: RollId): ImportState => {
  const d = data();
  return {
    step: 'folder',
    mode,
    target: target ?? d.order[0] ?? '',
    name: '',
    stock: null,
    format: null,
    camera: '',
    lens: '',
    recipe: 'stock',
    from: '',
    to: '',
    scanDate: '',
    settings: null,
    askWhenRead: null,
    upsideDown: false,
    empty: null,
    imported: null,
  };
};

/** A folder summed up suggests its scan date (FR-LIB-05) until one is typed, asks about its settings again (FR-IMP-09) and starts the right way up. */
export function watchImport(app: typeof useApp) {
  useData.subscribe((d, prev) => {
    const l = d.importFolder.listing;
    if (!l || l === prev.importFolder.listing) return;
    const s = app.getState();
    s.impSet({ scanDate: showDay(l.scanDate), settings: null, askWhenRead: null, upsideDown: false });
    // Stepped to with ← →, it only says so: a question on every folder passed would be in the way.
    if (s.imp.askWhenRead === l.path && s.screen === 'import' && !s.overlay && settingsAnswers(l).length)
      s.openOverlay('importSettings');
  });
}

export interface ImportActions {
  impSet(p: Partial<ImportState>): void;
  /** The import's scan setup changed (FR-IMP-06): the core works out what follows. */
  changeImport(patch: ImportPatch): Promise<void>;
  /** The flat-field the setup step shows, checked against the folder (FR-LENS-03). */
  checkImportFlat(): Promise<void>;
  /** Read in the background; one asked for meanwhile is read instead. `ask`: chosen on purpose, its question opens once it's read. */
  readFolder(path: string, ask?: boolean): Promise<void>;
  /** ← and →: the folder `by` places beside the one on show (FR-IMP-01). */
  stepFolder(by: number): void;
  /** The folder picker, opened beside the folder on show if there is one. */
  chooseFolder(): Promise<void>;
  /** "Choose another file…": a flat-field from anywhere. */
  chooseFlatFile(): Promise<void>;
  /** The film's other side to the camera (FR-GEO-03). */
  impFlipSide(): void;
  /** The roll the other way up (FR-GEO-12). */
  impTurn(): void;
  /** A folder dropped on the window starts an import (FR-IMP-01). */
  dropFolder(path: string): Promise<void>;
  impNext(): Promise<void>;
  impPrev(): void;
  /** The focused group's choice, or else the step's, moved by `by`, round its options. */
  impChoose(by: number): void;
  /** "Import without one": no flat-field. */
  impWithoutFlat(): void;
  /** From the folder step of a repeat roll, the steps from its setup (FR-IMP-11). */
  impChangeSetup(): void;
  answerSettings(answer: SettingsAnswer): Promise<void>;
}

export interface ImportHost
  extends
    SliceHost<{ imp: ImportState; screen: Screen; overlay: Overlay }, { imp: ImportState }>,
    OverlayHost<'importSettings', object> {
  /** A new import, the one under way let go. */
  newImport(): void;
  openVariant(roll: RollId, ref: VariantRef, frame?: number): Promise<void>;
  openRoll(roll: RollId, row: VariantRef): void;
  /** A new variant from auto of the roll page's selected scan. */
  newVariant(): Promise<void>;
}

export function importActions(host: ImportHost): ImportActions {
  const impSet = (p: Partial<ImportState>) => host.set({ imp: { ...host.state().imp, ...p } });
  const changeImport = async (patch: ImportPatch) => void (await host.send({ type: 'changeImport', patch }));
  const view = () => data().importView;

  const readFolder = async (path: string, ask = false) => {
    // Another folder, dropped on the window while the last one's question was open, asks its own (FR-IMP-09).
    if (host.state().overlay === 'importSettings') host.close();
    impSet({ askWhenRead: ask ? path : null, empty: null });
    try {
      await backend().call({ type: 'scanFolder', path });
    } catch (e) {
      if (!(e instanceof CommandFailure)) throw e;
      // A folder of folders: the scans under it can be looked for instead (FR-LIB-15).
      if (e.error.type === 'emptyFolder') impSet({ empty: path });
      else {
        const text = errorText(e.error);
        if (text) host.say(text);
      }
    }
  };

  const chooseFolder = async () => {
    // Another: the picker opens beside the folder on show, among its neighbours.
    const { reading, listing } = data().importFolder;
    const near = reading?.path ?? listing?.path;
    const path = await backend().platform.chooseFolder(near ? { near } : undefined);
    if (path) await readFolder(path, true);
  };

  const chooseFlatFile = async () => {
    const path = await backend().platform.chooseRaw(data().catalog.rawExtensions);
    if (path) await changeImport({ flatFile: path });
  };

  const newRoll = (im: ImportState): RollMeta => ({
    id: '',
    name: im.name,
    stock: im.stock,
    format: importFormat(im, view()),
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
      upsideDown: im.upsideDown,
    });
    // Refused: back where it was started, the folder step for a repeat roll.
    if (reply?.type !== 'imported') {
      impSet({ step: im.step });
      return;
    }
    impSet({ imported: { roll: reply.roll, scan: reply.scan, adopted: false } });
  };

  /** Its scan and roll come back as they were (FR-LIB-12), so the other steps don't apply. */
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
      host.say(`${data().rolls[roll]?.name ?? 'The roll'} is back, with its settings`);
      return;
    }
    const ref = { scan, variant: 'default' };
    if (imp.mode === 'new') {
      await host.openVariant(roll, ref, 0);
    } else {
      host.openRoll(imp.target, ref);
      host.say('New scan added');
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
    // Still on the folder step, now a new folder's: it asks which way up. The settings go aside when the import starts.
    startOver: () => impSet({ settings: 'startOver' }),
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
    impTurn() {
      impSet({ upsideDown: !host.state().imp.upsideDown });
    },
    async dropFolder(path) {
      const s = host.state();
      if (s.screen === 'import' && s.imp.step === 'progress') {
        // Not while an import is under way; after one, a new import.
        if (!importProgress(s.imp, data().imports).finished) return;
        host.newImport();
      } else if (s.screen === 'import') impSet({ step: 'folder' });
      else host.newImport();
      await readFolder(path, true);
    },
    async impNext() {
      // A field's text is committed as it's left: ↵ in one continues with what was typed.
      blurActive();
      const im = host.state().imp;
      const { action, refusal } = importNext(im, data(), importProgress(im, data().imports).finished);
      if (action) await next[action]();
      else if (refusal) host.say(refusal);
    },
    impPrev() {
      const prev = prevStep(host.state().imp.step);
      if (prev) impSet({ step: prev });
    },
    impChoose(by) {
      const im = host.state().imp;
      const focused = focusedChoice();
      switch (isChoice(focused) ? focused : stepChoice(im)) {
        case 'mode':
          return impSet({ mode: cycle(choiceOptions('mode', data()), im.mode, by) });
        case 'side':
          return void changeImport({ mirrored: cycle(IMPORT_CHOICES.side, view()?.mirrored ?? false, by) });
        case 'turn':
          return impSet({ upsideDown: cycle(IMPORT_CHOICES.turn, im.upsideDown, by) });
        case 'flat':
          return void changeImport({ flat: cycle(choiceOptions('flat', data()), shownFlat(view()), by) });
        case 'format':
          return impSet({
            format: cycle(
              formatOptions().map((o) => o.value),
              importFormat(im, view()),
              by,
            ),
          });
        case null:
          return;
      }
    },
    impWithoutFlat() {
      void changeImport({ flat: 'none' });
    },
    impChangeSetup() {
      impSet({ step: 'setup' });
    },
    async answerSettings(answer) {
      if (!settingsAnswers(data().importFolder.listing).includes(answer)) return;
      host.close();
      await answers[answer]();
    },
  };
}
