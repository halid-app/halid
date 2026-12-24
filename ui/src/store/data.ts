// The backend's data (SPEC §9.3): `applyBatch` replaces only what an event names, so a frame tile re-renders only for its frame (§9.1).
import { create } from 'zustand';
import type {
  Batch,
  CatalogStock,
  Control,
  ControlSpec,
  ControlValue,
  Copied,
  Event,
  ExportPreset,
  FindView,
  FlatCheck,
  FolderListing,
  FolderReading,
  FormatInfo,
  FrameId,
  FrameState,
  FrameView,
  ImportView,
  JobView,
  KeyOverride,
  LibraryView,
  Preferences,
  PreviewMode,
  Recipe,
  RollEntry,
  RollId,
  Scan,
  ScanId,
  SetupView,
  StateProblem,
  Stock,
  TokenSpec,
  VariantView,
} from '../backend/contract.gen';
import type { Flats } from '../domain/setups';
import type { Screen } from '../domain/types';

export interface OpenScan {
  roll: RollId;
  scan: Scan;
  variant: VariantView;
  /** In frame order. */
  frameIds: FrameId[];
  framesPerStrip: number;
  offline: boolean;
  /** Where its settings are kept when its folder can't take them (FR-DATA-02). */
  keptAt: string | null;
}

export interface Catalog {
  formats: FormatInfo[];
  stocks: CatalogStock[];
  rawExtensions: string[];
  /** Every setting's control: the settings registry (SPEC §9.3). */
  controls: ControlSpec[];
  tokens: TokenSpec[];
}

/** By stage (FR-IMP-04): read, found on their captures (`check`: unsure, FR-GEO-01), rendered; and the files that couldn't be read. */
export type ImportProgress = Omit<Extract<Event, { type: 'importProgress' }>, 'type' | 'scan'>;

/** The folder being read, and the one last summed up, shown until another is (FR-IMP-01). */
export interface ImportFolder {
  reading: FolderReading | null;
  listing: FolderListing | null;
}

export interface DataState {
  rolls: Record<RollId, RollEntry>;
  /** Every roll, as the library lists them; new rolls first. */
  order: RollId[];
  offline: Record<ScanId, true>;
  /** The scans whose saved settings can't be read, and why (NFR-REL-02): they don't open. */
  unreadable: Record<ScanId, StateProblem>;
  customStocks: Stock[];
  /** The last used first, with how each has been used. */
  setups: SetupView[];
  /** The flat-field files the setups and scans use, as the backend checked them (FR-LENS-03). */
  flats: Flats;
  /** The recipes, in the order they were made (FR-ADJ-06). */
  recipes: Recipe[];
  /** The recipe last used with each stock, by the stock's ID: what an import of it starts with. */
  recipeByStock: Partial<Record<string, string>>;
  /** The export presets (FR-EXP-08), and whether the settings in use have changed since the chosen one. */
  exportPresets: ExportPreset[];
  presetChanged: boolean;
  /** Imports this session, by the scan they made. */
  imports: Record<ScanId, ImportProgress>;
  importFolder: ImportFolder;
  /** The import being set up, as the core works it out from its choices and its folder (FR-IMP-06). */
  importView: ImportView | null;
  /** The search for every scan under a folder (FR-LIB-15), as the core sorts what it found. */
  find: FindView | null;
  /** Scans whose files changed on another computer while they had changes to save here, oldest first (FR-DATA-09). */
  changedElsewhere: ScanId[];
  /** Null until the backend sends them. */
  preferences: Preferences | null;
  /** The preferences as their controls read them (the Preferences sheet). */
  preferenceValues: Values;
  /** The user's key map changes (FR-KEY-06): keys/keymap.ts applies them to the preset. */
  keymap: KeyOverride[];
  /** Where previews render, and what the GPU's self-test found (FR-VIEW-05). */
  preview: PreviewMode;
  view: LibraryView | null;
  /** The roll page's variant (FR-LIB-13), as the core sends it: none offline. */
  rollVariant: VariantView | null;
  open: OpenScan | null;
  frames: Record<FrameId, FrameView>;
  /** What "Copy" kept, and the groups a plain paste takes (FR-ROLL-01, -02). */
  clipboard: Copied | null;
  catalog: Catalog;
  /** The export queue: running, waiting, then finished jobs (FR-EXP-05). */
  exports: JobView[];
  /** Export destinations by folder, as the shell last found them: whether each can be written to (FR-EXP-10). */
  writable: Record<string, boolean>;
}

/** Settings by control, as the registry reads them. */
export type Values = { [key in Control]?: ControlValue };

export const emptyData = (): DataState => ({
  rolls: {},
  order: [],
  offline: {},
  unreadable: {},
  customStocks: [],
  setups: [],
  flats: {},
  recipes: [],
  recipeByStock: {},
  exportPresets: [],
  presetChanged: false,
  imports: {},
  importFolder: { reading: null, listing: null },
  importView: null,
  find: null,
  changedElsewhere: [],
  preferences: null,
  preferenceValues: {},
  keymap: [],
  preview: { gpu: false, fallback: false, status: { type: 'untested' } },
  view: null,
  rollVariant: null,
  open: null,
  frames: {},
  clipboard: null,
  catalog: { formats: [], stocks: [], rawExtensions: [], controls: [], tokens: [] },
  exports: [],
  writable: {},
});

export const useData = create<DataState>()(emptyData);

const flatsOf = (checks: FlatCheck[]): Flats => Object.fromEntries(checks.map((c) => [c.flat, c.state]));

const byId = <T, K extends string>(items: T[], id: (t: T) => K) =>
  Object.fromEntries(items.map((t) => [id(t), t])) as Record<K, T>;

function apply(s: DataState, e: Event): DataState {
  switch (e.type) {
    case 'library':
      return {
        ...s,
        rolls: byId(e.rolls, (r) => r.id),
        order: e.rolls.map((r) => r.id),
        offline: Object.fromEntries(e.offline.map((id) => [id, true])),
        unreadable: Object.fromEntries(e.unreadable.map((u) => [u.scan, u.problem])),
        customStocks: e.customStocks,
        setups: e.setups,
        flats: flatsOf(e.flats),
      };
    case 'rollsChanged': {
      const rolls = { ...s.rolls };
      const added = e.rolls.filter((r) => !rolls[r.id]).map((r) => r.id);
      for (const r of e.rolls) rolls[r.id] = r;
      return { ...s, rolls, order: added.length ? [...added, ...s.order] : s.order };
    }
    case 'rollsRemoved': {
      const rolls = { ...s.rolls };
      for (const id of e.rolls) delete rolls[id];
      return { ...s, rolls, order: s.order.filter((id) => !e.rolls.includes(id)) };
    }
    case 'scanStatus': {
      const offline = { ...s.offline };
      if (e.offline) offline[e.scan] = true;
      else delete offline[e.scan];
      const open = s.open?.scan.id === e.scan ? { ...s.open, offline: e.offline } : s.open;
      return { ...s, offline, open };
    }
    case 'scanUnreadable': {
      const unreadable = { ...s.unreadable };
      if (e.problem) unreadable[e.scan] = e.problem;
      else delete unreadable[e.scan];
      return { ...s, unreadable };
    }
    case 'scanKeptAt':
      return s.open?.scan.id === e.scan ? { ...s, open: { ...s.open, keptAt: e.at } } : s;
    case 'customStocks':
      return { ...s, customStocks: e.stocks };
    case 'setups':
      return { ...s, setups: e.setups };
    case 'flats':
      return { ...s, flats: flatsOf(e.flats) };
    case 'recipes':
      return { ...s, recipes: e.recipes, recipeByStock: e.byStock };
    case 'exportPresets':
      return { ...s, exportPresets: e.presets, presetChanged: e.changed };
    case 'preferences':
      return { ...s, preferences: e.preferences, preferenceValues: e.controls };
    case 'keyMap':
      return { ...s, keymap: e.overrides };
    case 'importProgress': {
      const { total, read, detected, rendered, failed, check, done } = e;
      return { ...s, imports: { ...s.imports, [e.scan]: { total, read, detected, rendered, failed, check, done } } };
    }
    case 'folderReading':
      return { ...s, importFolder: { ...s.importFolder, reading: e.reading } };
    case 'folderListed':
      return { ...s, importFolder: { ...s.importFolder, listing: e.listing } };
    case 'import':
      return { ...s, importView: e.import };
    case 'findScans':
      return { ...s, find: e.find };
    case 'changedElsewhere':
      return { ...s, changedElsewhere: e.scans };
    case 'libraryView':
      return { ...s, view: e.view };
    case 'exports':
      return { ...s, exports: e.jobs };
    case 'destination':
      return { ...s, writable: { ...s.writable, [e.folder]: e.writable } };
    case 'scanOpened': {
      const { snapshot: o } = e;
      return {
        ...s,
        open: {
          roll: o.roll,
          scan: o.scan,
          variant: o.variant,
          frameIds: o.frames.map((f) => f.id),
          framesPerStrip: o.framesPerStrip,
          offline: o.offline,
          keptAt: o.keptAt,
        },
        frames: byId(o.frames, (f) => f.id),
      };
    }
    case 'scanClosed':
      return { ...s, open: null, frames: {} };
    case 'framesChanged':
      return { ...s, frames: { ...s.frames, ...byId(e.frames, (f) => f.id) } };
    case 'variantChanged':
      return s.open ? { ...s, open: { ...s.open, variant: e.variant } } : s;
    case 'rollVariant':
      return { ...s, rollVariant: e.variant };
    // Not data: the session tells the user (store/session.ts).
    case 'saveFailed':
    case 'variantNotDeleted':
    case 'restored':
    case 'scanReloaded':
    case 'suggested':
    case 'taught':
      return s;
    case 'clipboard':
      return { ...s, clipboard: e.copied };
    case 'previewMode':
      return { ...s, preview: e.mode };
    case 'frameRendered': {
      const f = s.frames[e.frame];
      // A render of an older revision: the frame has changed since.
      if (!f || f.rev > e.rev) return s;
      return { ...s, frames: { ...s.frames, [e.frame]: { ...f, stats: e.stats, verdict: e.verdict } } };
    }
  }
}

/** The session has them from its start (store/session.ts), before anything renders. */
export function preferences(s: Pick<DataState, 'preferences'> = useData.getState()): Preferences {
  if (!s.preferences) throw new Error('the preferences arrive with the session’s first snapshot');
  return s.preferences;
}

// Pure: the app store reads these from `getState()`, the hooks (store/hooks.ts) subscribe to them.

export const libraryRolls = (d: Pick<DataState, 'view' | 'rolls'> = useData.getState()): RollEntry[] =>
  (d.view?.rolls ?? []).flatMap((id) => (d.rolls[id] ? [d.rolls[id]] : []));

/** The library's selected roll: the last one once the list is shorter than the selection. */
export const selectedRoll = (d: Pick<DataState, 'view' | 'rolls'>, libSel: number): RollEntry | undefined => {
  const list = libraryRolls(d);
  return list[Math.min(libSel, list.length - 1)];
};

export interface OnShow {
  screen: Screen;
  rollId: RollId | null;
  libSel: number;
  sleeveOpen: RollId | null;
}

/** The roll on show, which the roll's commands act on: on the library its sleeve page's or the selected one. */
export const rollOnShow = (d: Pick<DataState, 'rolls' | 'view'>, s: OnShow): RollEntry | undefined => {
  if (s.screen !== 'library') return s.rollId ? d.rolls[s.rollId] : undefined;
  return s.sleeveOpen ? d.rolls[s.sleeveOpen] : selectedRoll(d, s.libSel);
};

/** The open scan's frame states, in frame order. */
export const openStates = (d: Pick<DataState, 'open' | 'frames'> = useData.getState()): FrameState[] =>
  d.open ? d.open.frameIds.map((id) => d.frames[id]?.edit.state ?? 'auto') : [];

export const frameAt = (d: Pick<DataState, 'open'>, i: number): FrameId | undefined => d.open?.frameIds[i];

/** Apply one batch of events as one change. */
export function applyBatch(batch: Batch) {
  useData.setState((s) => batch.events.reduce(apply, s), true);
}
