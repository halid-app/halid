// The import wizard (FR-IMP-01…07), a slice of the app store: the folder
// and what it holds, the settings it already has (#228), the roll it makes
// or joins, its recipe, the scan setup and its flat-field, and the import's
// progress once the backend has it.
import { backend } from '../backend';
import type {
  FolderListing,
  ImportTarget,
  Pick as VariantRef,
  Reply,
  Request,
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
import type { NamedFormat } from '../domain/formats';
import type { Screen } from '../domain/types';
import { fileIn } from '../lib/paths';
import { useData, type DataState } from './data';
import type { Messages } from './messages';

/**
 * Where the import's flat-field comes from (FR-IMP-06): the one suggested
 * (`suggestedFlat`), a file picked with "Choose another file…", or none.
 */
export type FlatChoice = 'suggested' | 'file' | 'none';

/** The import wizard (FR-IMP-01…07). */
export interface ImportState {
  step: number;
  listing: FolderListing | null;
  mode: 'new' | 'existing';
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
   * A folder with a scan's settings (#228): imported with them, or as new,
   * the settings set aside.
   */
  existing: 'keep' | 'startOver';
  /** What the import made, once the backend has it; `adopted` when it came back with its own settings. */
  imported: { roll: RollId; scan: ScanId; adopted: boolean } | null;
}

/** What a folder to import already has of Halid's settings (FR-LIB-12, #228), as the folder step tells it. */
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
  const roll = Object.values(rolls).find((r) => r.scans.some((e) => e.id === s.scan.scan));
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

/**
 * A new import: nothing about the roll made up (FR-LIB-06). Its stock,
 * dates, camera and lens are the user's to give; the camera and lens
 * fields offer the library's earlier ones.
 */
export const initialImport = (mode: ImportState['mode'] = 'new', target?: RollId): ImportState => {
  const d = data();
  return {
    step: 0,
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
    existing: 'keep',
    imported: null,
  };
};

export interface ImportActions {
  impSet(p: Partial<ImportState>): void;
  /** Sum up a folder to import (FR-IMP-02); its capture time is the scan date (FR-LIB-05). */
  readFolder(path: string): Promise<void>;
  chooseFolder(): Promise<void>;
  /** "Choose another file…": a flat-field from anywhere. */
  chooseFlatFile(): Promise<void>;
  /** A folder dropped on the window starts an import (FR-IMP-01). */
  dropFolder(path: string): Promise<void>;
  impNext(): Promise<void>;
  impPrev(): void;
}

/** What the import needs from the app store it lives in. */
export interface ImportHost {
  state(): { imp: ImportState; screen: Screen };
  set(p: { imp: ImportState }): void;
  send(command: Request, messages?: Messages): Promise<Reply | null>;
  toast(msg: string): void;
  /** Import, from the start. */
  goImport(): void;
  openVariant(roll: RollId, ref: VariantRef, frame?: number): Promise<void>;
  /** The roll page, with `row` selected. */
  openRoll(roll: RollId, row: VariantRef): void;
}

export function importActions(host: ImportHost): ImportActions {
  const impSet = (p: Partial<ImportState>) => host.set({ imp: { ...host.state().imp, ...p } });

  const readFolder = async (path: string) => {
    const reply = await host.send({ type: 'scanFolder', path });
    if (reply?.type !== 'folder') return;
    const first = reply.listing.captured?.first;
    impSet({
      listing: reply.listing,
      scanDate: first ? showTime(first)[0] : '',
      flat: 'suggested',
      flatFile: null,
      existing: 'keep',
    });
  };

  const chooseFolder = async () => {
    const path = await backend().platform.chooseFolder();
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
    // A folder with settings got this far to start over: they're set aside first (#228).
    const found = foundSettings(im.listing, data().rolls).kind;
    impSet({ step: 4 });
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
      impSet({ step: 3 });
      return;
    }
    impSet({ imported: { roll: reply.roll, scan: reply.scan, adopted: false } });
  };

  /**
   * The folder imported with its own settings (FR-LIB-12, #228): its scan
   * and its roll come back as they were, so the other steps don't apply.
   */
  const adopt = async () => {
    const im = host.state().imp;
    if (!im.listing) return;
    impSet({ step: 4 });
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
      impSet({ step: 0 });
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
      const first = r?.scans.find((e) => e.id === scan)?.summary?.variants[0]?.id ?? 'default';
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

  return {
    impSet,
    readFolder,
    chooseFolder,
    chooseFlatFile,
    async dropFolder(path) {
      const s = host.state();
      if (s.screen === 'import' && s.imp.step === 4) {
        // Not while an import is under way; after one, a new import.
        if (!importProgress(s.imp, data().imports).finished) return;
        host.goImport();
      } else if (s.screen === 'import') impSet({ step: 0 });
      else host.goImport();
      await readFolder(path);
    },
    async impNext() {
      const im = host.state().imp;
      if (im.step === 0 && !im.listing) return chooseFolder();
      if (im.step === 0) {
        const found = foundSettings(im.listing, data().rolls).kind;
        if (found === 'inLibrary' || found === 'blocked') return;
        if (found === 'saved' && im.existing === 'keep') return adopt();
      }
      if (im.step < 3) return impSet({ step: im.step + 1 });
      if (im.step === 3 && im.flat === 'file' && !im.flatFile) return chooseFlatFile();
      if (im.step === 3) return startImport();
      if (im.step === 4 && importProgress(im, data().imports).finished) return finishImport();
    },
    impPrev() {
      const im = host.state().imp;
      if (im.step > 0 && im.step < 4) impSet({ step: im.step - 1 });
    },
  };
}
