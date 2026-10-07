// UI state and actions. What's on screen, the cursor, the layout, overlays,
// pickers, the palette and the library query being typed are the UI's own.
// Everything about rolls, scans and frames is the backend's (SPEC §9.3):
// actions send it commands, and the data comes back through `useData`.
// The behaviour follows the Claude Design prototype (v3, and v6 for Edit).
import { create } from 'zustand';
import { backend, CommandFailure } from '../backend';
import * as latency from '../backend/latency';
import type {
  Action,
  Command,
  Control,
  Crop,
  Filters,
  FolderListing,
  Format,
  FrameState,
  ImportTarget,
  LabControl,
  LabCorrection,
  LibraryQuery,
  Op,
  Pick as VariantRef,
  Process,
  Reply,
  RollEntry,
  RollId,
  RollPatch,
  ScanId,
  ScanSetup,
  ShotDates,
  Sort,
  Stock,
  Surface,
} from '../backend/contract.gen';
import { addDays, addMonths, formatDay, parseDay, showDay, showTime, toIso } from '../domain/dates';
import { exportCount } from '../domain/exportSummary';
import type { NamedFormat } from '../domain/formats';
import { DEFAULT_QUERY, NO_FILTERS } from '../domain/library';
import { driveOf, isOffline, scansOf, summaryFrames, variantOf } from '../domain/rolls';
import { around, FAR, KEY_STEP, moved, onRebate, resized, zoomed, type Edge } from '../domain/region';
import { nextOpen } from '../domain/states';
import { colourText } from '../domain/steps';
import { catalogStock, PROCESS_NOTICES } from '../domain/stocks';
import type { DetailTab, LibView, ReviewMode, Screen, Surround } from '../domain/types';
import { keyLabel } from '../keys/describe';
import { fileIn } from '../lib/paths';
import { useData, type DataState } from './data';
import { blurActive, focusById, IDS } from './dom';
import { errorText, OFFLINE, type Messages } from './messages';
import { clampWidth, loadSidebar, saveSidebar, type SidebarLayout } from './persist';

export type Overlay = 'keys' | 'export' | 'remove' | 'delVar' | 'prefs' | null;
export type DateTarget = 'roll' | 'imp';
export type DateField = 'from' | 'to';

export interface DatePickerState {
  t: DateTarget;
  field: DateField;
  /** Any day in the month on show. */
  month: Date;
  /** The keyboard cursor. */
  hi: Date;
}

export interface StockPickerState {
  open: boolean;
  q: string;
  hi: number;
  target: 'roll' | 'import';
  /** "+ Add custom stock" open: the stock being entered (FR-LIB-03). */
  custom: CustomStockDraft | null;
}

/** A custom stock as typed: its ISO as text, digits only. */
export interface CustomStockDraft {
  name: string;
  process: Process;
  iso: string;
}

/** The film speed in a stock's name, as "Lomo 400" has: a guess for its ISO. */
export const isoInName = (name: string) => /\b(\d{2,5})\b/.exec(name)?.[1] ?? '';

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
  /** Shot dates as typed: "20 Sep 2026". */
  from: string;
  to: string;
  scanDate: string;
  /** What the import made, once the backend has it. */
  imported: { roll: RollId; scan: ScanId } | null;
}

/** What a sampler's rectangle lies on, or would set: the backend's dry run of it. */
export type Probe =
  { kind: 'base'; on: Surface; base: [number, number, number] | null } | { kind: 'neutral'; steps: LabCorrection };

/**
 * A sampler open in Edit (SPEC §10.2): the base eyedropper on the whole
 * capture, or Pick neutral on the photo. While one is open, ↵ applies it,
 * Esc cancels it, and the correction keys are off.
 */
export interface Sampling {
  kind: 'base' | 'neutral';
  /** The rectangle, normalised in the view the sampler shows: the capture, or the frame as it renders. */
  region: Crop;
  /** The base eyedropper's view: the negative, or converted (`N`). */
  negative: boolean;
  /** The base eyedropper's zoom, 1–8×. */
  zoom: number;
  /** The latest dry run of `region`. */
  probe: Probe | null;
}

export interface AppState {
  screen: Screen;
  /** Where Import was opened from, for its back button. */
  from: Screen;
  /** The roll on the roll page, or open in Review and Edit. */
  rollId: RollId | null;
  /** The variant Review and Edit show. */
  view: VariantRef | null;
  /** The cursor: the active frame's position in the open scan, from 0. */
  active: number;

  libView: LibView;
  libSel: number;
  sleeveOpen: RollId | null;
  /** The library query as typed; the backend's result is `useData().view`. */
  query: LibraryQuery;

  reviewMode: ReviewMode;
  surroundReview: Surround;
  surroundEdit: Surround;
  detailTab: DetailTab;
  before: boolean;
  /** Edit's sidebar: its width, and whether it's hidden (remembered: store/persist.ts). */
  sidebar: SidebarLayout;
  /** Show on frame (`P`): the clipping overlay. */
  clipping: boolean;
  /** The Levels tab's fine-tune shown before any point has moved. */
  fineTune: boolean;
  sampling: Sampling | null;

  /** The roll page's selected scan and variant. */
  rowSel: VariantRef | null;
  /** The roll page's Single day / Range switch, until the dates say. */
  shotMode: 'single' | 'range' | null;
  formFocus: boolean;
  stock: StockPickerState;
  dp: DatePickerState | null;
  imp: ImportState;

  overlay: Overlay;
  palette: { open: boolean; q: string; hi: number };
  toastMsg: string | null;
}

export interface Actions {
  toast(msg: string): void;

  // navigation
  openScan(id: RollId, frame?: number): Promise<void>;
  openVariant(id: RollId, ref: VariantRef, frame?: number): Promise<void>;
  openRoll(id: RollId): void;
  back(): void;
  goPrev(): boolean;
  goLibrary(): void;
  goImport(mode?: ImportState['mode'], target?: RollId): void;
  setScreen(screen: 'scan' | 'detail'): void;
  toggleEdit(): void;

  // frames (Review and Edit)
  step(k: LabControl, direction: 1 | -1, coarse: boolean): void;
  accept(): void;
  toggleAccept(): void;
  acceptStrip(): Promise<void>;
  applyRemaining(): Promise<void>;
  copyPrev(): void;
  skip(): void;
  reset(): void;
  undo(): Promise<void>;
  redo(): Promise<void>;
  go(i: number): void;
  strip(delta: number): void;

  // review and edit view
  setReviewMode(m: ReviewMode): void;
  cycleReviewMode(): void;
  setSurround(which: 'review' | 'edit', v: Surround): void;
  cycleSurround(): void;
  setDetailTab(t: DetailTab): void;
  setBefore(on: boolean): void;

  // Edit's settings and sidebar
  /** A setting changed with its control: a frame's or the variant's, from the active frame. */
  control(control: Control, op: Op, drag?: boolean): Promise<void>;
  resetColour(): void;
  /** Fine-tune on, or off: off puts the points back. */
  setFineTune(on: boolean): void;
  setClipping(on: boolean): void;
  setSidebarWidth(w: number): void;
  toggleSidebar(): void;

  // the samplers
  startSampling(kind: Sampling['kind']): void;
  setRegion(region: Crop): void;
  /** Move the rectangle a key's step (⇧: ten). */
  moveRegion(dx: number, dy: number, far: boolean): void;
  /** Push an edge out a key's step, or pull it in. */
  resizeRegion(edge: Edge, out: boolean): void;
  toggleNegative(): void;
  zoomSampling(inwards: boolean): void;
  applySampling(): Promise<void>;
  cancelSampling(): void;

  // library
  setLibView(v: LibView): void;
  setLibSel(i: number): void;
  setSort(s: Sort): void;
  setSearch(q: string): void;
  setFilter(patch: Partial<Filters>): void;
  clearFilters(): void;
  openSleeve(id: RollId, i?: number): void;
  closeSleeve(): void;
  locate(id: RollId): Promise<void>;
  libraryUndo(): Promise<void>;
  libraryRedo(): Promise<void>;

  // roll page
  setRoll(id: RollId, patch: RollPatch, messages?: Messages): void;
  setFormat(format: Format): void;
  setShotMode(mode: 'single' | 'range'): void;
  setRowSel(ref: VariantRef): void;
  moveRow(delta: number): void;
  setPick(): Promise<void>;
  newVariant(from: 'duplicate' | 'auto'): Promise<void>;
  askDelVar(): void;
  delVar(): Promise<void>;
  openSelVariant(): void;
  removeCur(): Promise<void>;
  setFormFocus(on: boolean): void;

  // stock picker
  stockFocus(target: StockPickerState['target']): void;
  stockQuery(q: string): void;
  stockMove(delta: number, count: number): void;
  stockClose(): void;
  stockPick(st: Stock): void;
  /** "+ Add custom stock": a form for its name, process and ISO. */
  stockCustom(): void;
  stockCustomSet(p: Partial<CustomStockDraft>): void;
  /** Save the custom stock (the backend gives it its ID) and pick it. */
  stockCustomAdd(): Promise<void>;
  /** Back to the list. */
  stockCustomCancel(): void;

  // date picker
  dpOpen(t: DateTarget, field: DateField): void;
  dpClose(): void;
  dpMove(days: number, months: number): void;
  dpPick(d: Date): void;
  /** A date typed into a field, or cleared (""). */
  dpSet(t: DateTarget, field: DateField, value: string): void;
  /** Both shot dates at once ("" for none). */
  setDates(t: DateTarget, from: string, to: string): void;

  // import
  impSet(p: Partial<ImportState>): void;
  chooseFolder(): Promise<void>;
  /** "Choose another file…": a flat-field from anywhere. */
  chooseFlatFile(): Promise<void>;
  /** A folder dropped on the window starts an import (FR-IMP-01). */
  dropFolder(path: string): Promise<void>;
  impNext(): Promise<void>;
  impPrev(): void;

  /** Change a preference with its control (FR-DATA-06); the backend saves them. */
  setPreference(control: Control, op: Op): Promise<void>;

  // overlays
  setOverlay(o: Overlay): void;
  openExport(): void;
  doExport(all: boolean): void;
  openPalette(): void;
  closePalette(): void;
  setPaletteQuery(q: string): void;
  setPaletteHi(hi: number): void;
}

export type Store = AppState & Actions;

// ---- selectors ---------------------------------------------------------------

const data = () => useData.getState();

/** The roll on show: the roll page's or the open scan's, else the library's first. */
export const curRoll = (s: Pick<AppState, 'rollId'>): RollEntry | undefined => {
  const d = data();
  return (s.rollId ? d.rolls[s.rollId] : undefined) ?? d.rolls[d.order[0]];
};

/** The rolls the library shows, in order: the backend's answer to the query. */
export const libList = (): RollEntry[] => {
  const d = data();
  return (d.view?.rolls ?? []).flatMap((id) => (d.rolls[id] ? [d.rolls[id]] : []));
};

/** The open scan's frame states, in frame order. */
export const openStates = (): FrameState[] => {
  const d = data();
  return d.open ? d.open.frameIds.map((id) => d.frames[id]?.edit.state ?? 'auto') : [];
};

/** The active frame's ID. */
export const activeFrame = (s: Pick<AppState, 'active'>) => data().open?.frameIds[s.active];

export const reviewCount = (s: Pick<AppState, 'reviewMode'>) => {
  const per = data().open?.framesPerStrip ?? 6;
  return s.reviewMode === 'single' ? 1 : per >= 6 ? 3 : 2;
};

export const surroundOf = (s: AppState) => (s.screen === 'detail' ? s.surroundEdit : s.surroundReview);

/** The variant open in the backend. */
const openRef = (): VariantRef | null => {
  const o = data().open;
  return o && { scan: o.scan.id, variant: o.variant.meta.id };
};

const onScan = (s: AppState) => s.screen === 'scan' || s.screen === 'detail';

/** Shot on a single day: no end date, unless the roll page switched to Range. */
export const isSingleDay = (s: Pick<AppState, 'shotMode'>, r: RollEntry | undefined) =>
  s.shotMode ? s.shotMode === 'single' : !r?.shot.end;

/** What Export acts on: the open variant in Review and Edit, else the roll's pick. */
export function exportTarget(s: AppState) {
  const d = data();
  if (onScan(s) && d.open) return { states: openStates(), path: pathOf(d.open.scan.id) };
  const r = curRoll(s);
  if (!r) return null;
  const { scan, variant } = variantOf(scansOf(r, d.setups), r.pick);
  return { states: summaryFrames(scan, variant).map((f) => f.state), path: scan?.entry.path };
}

const pathOf = (scan: ScanId) => {
  for (const r of Object.values(data().rolls)) for (const s of r.scans) if (s.id === scan) return s.path;
  return undefined;
};

// ---- module-level effects ------------------------------------------------------

let toastTimer: ReturnType<typeof setTimeout> | undefined;

/** Pages visited, for Esc ("back to the page you came from"). */
const navHistory: { screen: Screen; rollId: RollId | null; view: VariantRef | null }[] = [];
let popping = false;

const SURROUNDS: Surround[] = ['black', 'dark', 'mid'];
const REVIEW_MODES: ReviewMode[] = ['grid', 'strip', 'single'];
const today = () => {
  const d = new Date();
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
};
const clamp = (i: number, n: number) => Math.max(0, Math.min(n - 1, i));
const same = (a: VariantRef | null | undefined, b: VariantRef | null | undefined) =>
  !!a && !!b && a.scan === b.scan && a.variant === b.variant;

/** The frames an import makes: every RAW file but the flat-field. */
export const importFrames = (l: FolderListing | null) => (l ? l.files.length - (l.flatField ? 1 : 0) : 0);

/**
 * The flat-field the setup step suggests: the folder's own, when one of
 * its files looks like one (FR-IMP-02), or else the named setup's.
 */
export function suggestedFlat(imp: ImportState, setups: readonly ScanSetup[]) {
  if (imp.listing?.flatField) return { path: fileIn(imp.listing.path, imp.listing.flatField), from: 'folder' as const };
  const flat = setups.find((s) => s.name === imp.setup.trim())?.flatField;
  return flat ? { path: flat, from: 'setup' as const } : null;
}

/** The flat-field the import will use, if any. */
export const chosenFlat = (imp: ImportState, setups: readonly ScanSetup[]) =>
  imp.flat === 'suggested' ? (suggestedFlat(imp, setups)?.path ?? null) : imp.flat === 'file' ? imp.flatFile : null;

/** How far the import has got (FR-IMP-04): its frames read, of all of them. */
export function importProgress(imp: ImportState, imports: DataState['imports']) {
  const p = imp.imported ? imports[imp.imported.scan] : undefined;
  return {
    done: p?.read ?? 0,
    total: p?.total ?? importFrames(imp.listing),
    failed: p?.failed ?? [],
    finished: !!p && p.read >= p.total,
  };
}

export const initialImport = (mode: ImportState['mode'] = 'new', target?: RollId): ImportState => {
  const d = data();
  const ektar = d.catalog.stocks.find((c) => c.id === 'kodak-ektar-100');
  return {
    step: 0,
    listing: null,
    mode,
    target: target ?? d.order[0] ?? '',
    flat: 'suggested',
    flatFile: null,
    stock: ektar ? catalogStock(ektar) : null,
    format: '35mm',
    camera: 'Nikon F3',
    lens: 'Nikkor 50mm f/1.4',
    setup: d.setups[0]?.name ?? '',
    from: '20 Sep 2026',
    to: '21 Sep 2026',
    scanDate: '',
    imported: null,
  };
};

export const initialState = (): AppState => ({
  screen: 'library',
  from: 'library',
  rollId: null,
  view: null,
  active: 0,
  libView: 'strips',
  libSel: 0,
  sleeveOpen: null,
  query: DEFAULT_QUERY,
  reviewMode: 'grid',
  surroundReview: 'black',
  surroundEdit: 'black',
  detailTab: 'Lab',
  before: false,
  sidebar: loadSidebar(),
  clipping: false,
  fineTune: false,
  sampling: null,
  rowSel: null,
  shotMode: null,
  formFocus: false,
  stock: { open: false, q: '', hi: 0, target: 'roll', custom: null },
  dp: null,
  imp: initialImport(),
  overlay: null,
  palette: { open: false, q: '', hi: 0 },
  toastMsg: null,
});

export const useApp = create<Store>()((set, get) => {
  /**
   * Send a command. Resolves with its reply once the data has caught up, or
   * with null after telling the user why the backend refused it.
   */
  const send = async (command: Command, messages?: Messages): Promise<Reply | null> => {
    try {
      return await backend().call(command);
    } catch (e) {
      if (!(e instanceof CommandFailure)) throw e;
      const text = errorText(e.error, messages);
      if (text) get().toast(text);
      return null;
    }
  };

  /** A Lab-mode action on the active frame. */
  const act = (action: Action) => {
    const frame = activeFrame(get());
    if (!frame) return Promise.resolve(null);
    latency.changed(frame);
    return send({ type: 'applyAction', frame, action });
  };

  /** A sampler's command on its rectangle: a dry run, or applied. */
  const sample = (sampling: Sampling, frame: string, apply: boolean, messages?: Messages) =>
    send(
      { type: sampling.kind === 'base' ? 'sampleBase' : 'pickNeutral', frame, region: sampling.region, apply },
      messages,
    );

  /**
   * Ask what the rectangle lies on, or would set. One dry run at a time:
   * while one is out, the rectangle may move on, and the latest is asked
   * about when it returns.
   */
  let probing = false;
  const probe = async () => {
    const sampling = get().sampling;
    const frame = activeFrame(get());
    if (!sampling || !frame || probing) return;
    probing = true;
    // A dry run that can't answer yet (the frame hasn't rendered) says nothing.
    const reply = await sample(sampling, frame, false, { noCapture: null, notRendered: null, inactive: null });
    probing = false;
    const now = get().sampling;
    if (!now) return;
    if (now.region !== sampling.region) return void probe();
    if (reply?.type === 'baseProbed')
      set({ sampling: { ...now, probe: { kind: 'base', on: reply.on, base: reply.base } } });
    else if (reply?.type === 'neutralPicked')
      set({ sampling: { ...now, probe: { kind: 'neutral', steps: reply.steps } } });
  };

  const withRegion = (region: Crop) => {
    const sampling = get().sampling;
    if (!sampling || region === sampling.region) return;
    set({ sampling: { ...sampling, region } });
    void probe();
  };

  const layout = (s: SidebarLayout) => {
    set({ sidebar: s });
    saveSidebar(s);
  };

  /** Write the cursor through, so reopening the scan returns to it (FR-DATA-04). */
  const reportCursor = () => {
    const frame = activeFrame(get());
    if (frame) void send({ type: 'setActiveFrame', frame });
  };

  const rollScans = () => {
    const r = curRoll(get());
    return r ? scansOf(r, data().setups) : [];
  };

  const query = (q: Partial<LibraryQuery>) => {
    const next = { ...get().query, ...q };
    set({ query: next });
    void send({ type: 'setLibraryQuery', query: next });
  };

  const dateValues = (t: DateTarget) => {
    const s = get();
    if (t === 'roll') {
      const r = curRoll(s);
      const single = isSingleDay(s, r);
      return { from: showDay(r?.shot.start), to: single ? '' : showDay(r?.shot.end), single };
    }
    return { from: s.imp.from, to: s.imp.to, single: false };
  };

  const finishImport = async () => {
    const { imp } = get();
    if (!imp.imported) return;
    if (imp.mode === 'new') {
      await get().openVariant(imp.imported.roll, { scan: imp.imported.scan, variant: 'default' }, 0);
    } else {
      get().openRoll(imp.target);
      set({ rowSel: { scan: imp.imported.scan, variant: 'default' } });
      get().toast('New scan added');
    }
  };

  const startImport = async () => {
    const s = get();
    const im = s.imp;
    if (!im.listing) return;
    const target: ImportTarget =
      im.mode === 'new'
        ? {
            type: 'newRoll',
            meta: {
              id: '',
              name: '',
              stock: im.stock,
              format: im.format,
              shot: { start: toIso(im.from) ?? undefined, end: toIso(im.to) ?? undefined },
              camera: im.camera,
              lens: im.lens,
              notes: '',
            },
          }
        : { type: 'existingRoll', roll: im.target };
    s.impSet({ step: 4 });
    const reply = await send({
      type: 'importScan',
      path: im.listing.path,
      target,
      setup: { name: im.setup, flat: chosenFlat(im, data().setups) },
      scanDate: toIso(im.scanDate),
    });
    if (reply?.type !== 'imported') {
      s.impSet({ step: 3 });
      return;
    }
    s.impSet({ imported: { roll: reply.roll, scan: reply.scan } });
  };

  /** Sum up a folder to import (FR-IMP-02); its capture time is the scan date (FR-LIB-05). */
  const readFolder = async (path: string) => {
    const reply = await send({ type: 'scanFolder', path });
    if (reply?.type !== 'folder') return;
    const first = reply.listing.captured?.first;
    get().impSet({
      listing: reply.listing,
      scanDate: first ? showTime(first)[0] : '',
      flat: 'suggested',
      flatFile: null,
    });
  };

  return {
    ...initialState(),

    toast(msg) {
      clearTimeout(toastTimer);
      set({ toastMsg: msg });
      toastTimer = setTimeout(() => set({ toastMsg: null }), 2400);
    },

    // ---- navigation --------------------------------------------------------

    async openScan(id, frame) {
      const r = data().rolls[id];
      if (!r) return;
      const { scan, variant } = variantOf(scansOf(r, data().setups), r.pick);
      if (scan && variant) await get().openVariant(id, { scan: scan.id, variant: variant.id }, frame);
    },
    async openVariant(id, ref, frame) {
      const reply = await send(
        { type: 'openScan', scan: ref.scan, variant: ref.variant },
        { offline: OFFLINE.review, notLoaded: OFFLINE.review },
      );
      const open = data().open;
      if (!reply || !open) return;
      const n = open.frameIds.length;
      set({
        screen: 'scan',
        rollId: id,
        view: { scan: ref.scan, variant: ref.variant },
        active: clamp(frame ?? open.variant.strip.activeFrame - 1, n),
        overlay: null,
        sleeveOpen: null,
        before: false,
      });
      if (frame !== undefined) reportCursor();
    },
    openRoll(id) {
      const r = data().rolls[id];
      if (!r) return;
      const scans = scansOf(r, data().setups);
      const { scan, variant } = variantOf(scans, r.pick);
      set({
        screen: 'roll',
        rollId: id,
        rowSel: scan && variant ? { scan: scan.id, variant: variant.id } : null,
        shotMode: null,
        overlay: null,
        sleeveOpen: null,
      });
    },
    back() {
      const s = get();
      if (s.screen === 'detail') set({ screen: 'scan' });
      else if (s.screen === 'scan') {
        if (s.rollId) s.openRoll(s.rollId);
      } else if (s.screen === 'import') {
        set({ screen: s.from === 'roll' ? 'roll' : 'library' });
      } else set({ screen: 'library', overlay: null });
    },
    goPrev() {
      const prev = navHistory.pop();
      const s = get();
      if (!prev) {
        if (s.screen !== 'library') {
          s.back();
          return true;
        }
        return false;
      }
      const scanPage = prev.screen === 'scan' || prev.screen === 'detail';
      if (scanPage && prev.view && prev.rollId && !same(prev.view, openRef())) {
        // Back to a variant that's no longer open: open it again.
        void s.openVariant(prev.rollId, prev.view).then(() => set({ screen: prev.screen }));
        return true;
      }
      popping = true;
      set({ screen: prev.screen, rollId: prev.rollId, view: prev.view, overlay: null, sleeveOpen: null });
      return true;
    },
    goLibrary() {
      set({ screen: 'library', overlay: null, sleeveOpen: null });
    },
    goImport(mode, target) {
      const sel = libList()[get().libSel]?.id;
      set((s) => ({
        screen: 'import',
        from: s.screen,
        overlay: null,
        sleeveOpen: null,
        imp: initialImport(mode, target ?? (s.screen === 'library' ? sel : (s.rollId ?? undefined))),
      }));
    },
    setScreen(screen) {
      set({ screen });
    },
    toggleEdit() {
      set((s) => ({ screen: s.screen === 'detail' ? 'scan' : 'detail' }));
    },

    // ---- frames --------------------------------------------------------------

    step(k, direction, coarse) {
      void act({ type: 'step', control: k, direction: direction > 0 ? 'increase' : 'decrease', coarse });
    },
    // Accept and skip act on the active frame in place; moving is always its own key.
    accept() {
      void act({ type: 'accept' });
    },
    toggleAccept() {
      void act({ type: 'toggleAccept' });
    },
    async acceptStrip() {
      const per = data().open?.framesPerStrip ?? 6;
      const start = Math.floor(get().active / per) * per;
      if (!(await act({ type: 'acceptStrip' }))) return;
      const states = openStates();
      if (start + per < states.length) {
        set({ active: nextOpen(states, start + per) });
        reportCursor();
      }
      get().toast('Strip accepted');
    },
    async applyRemaining() {
      const a = get().active;
      const reply = await act({ type: 'applyToRemaining' });
      if (reply?.type === 'changed') get().toast(`Applied frame ${a + 1}'s steps to ${reply.frames} frames`);
    },
    copyPrev() {
      void act({ type: 'copyPrevious' });
    },
    skip() {
      void act({ type: 'toggleSkip' });
    },
    reset() {
      void act({ type: 'reset' });
    },
    async undo() {
      const frame = activeFrame(get());
      if (frame && (await send({ type: 'undo', frame }))?.type === 'changed') get().toast('Undo');
    },
    async redo() {
      const frame = activeFrame(get());
      if (frame && (await send({ type: 'redo', frame }))?.type === 'changed') get().toast('Redo');
    },
    go(i) {
      const n = data().open?.frameIds.length ?? 0;
      if (!n) return;
      const active = clamp(i, n);
      if (active === get().active) return;
      set({ active });
      reportCursor();
    },
    strip(delta) {
      const s = get();
      const n = data().open?.frameIds.length ?? 0;
      if (s.screen === 'scan' && s.reviewMode !== 'grid') {
        const c = reviewCount(s);
        s.go(Math.floor(s.active / c) * c + delta * c);
        return;
      }
      const per = data().open?.framesPerStrip ?? 6;
      const st = Math.floor(s.active / per) + delta;
      if (st < 0 || st * per >= n) return;
      s.go(st * per + (s.active % per));
    },

    // ---- review and edit view ------------------------------------------------

    setReviewMode(reviewMode) {
      set({ reviewMode });
    },
    cycleReviewMode() {
      set((s) => ({ reviewMode: REVIEW_MODES[(REVIEW_MODES.indexOf(s.reviewMode) + 1) % 3] }));
    },
    setSurround(which, v) {
      set(which === 'edit' ? { surroundEdit: v } : { surroundReview: v });
    },
    cycleSurround() {
      const s = get();
      const next = SURROUNDS[(SURROUNDS.indexOf(surroundOf(s)) + 1) % 3];
      s.setSurround(s.screen === 'detail' ? 'edit' : 'review', next);
    },
    setDetailTab(detailTab) {
      set({ detailTab });
    },
    setBefore(before) {
      if (get().before !== before) set({ before });
    },

    // ---- Edit's settings and sidebar -------------------------------------------

    async control(control, op, drag = false) {
      await act({ type: 'control', control, op, ...(drag ? { drag } : {}) });
    },
    resetColour() {
      void act({ type: 'resetColour' });
    },
    setFineTune(on) {
      set({ fineTune: on });
      if (!on) void act({ type: 'resetFineTune' });
    },
    setClipping(clipping) {
      set({ clipping });
    },
    setSidebarWidth(w) {
      layout({ ...get().sidebar, width: clampWidth(w) });
    },
    toggleSidebar() {
      const hidden = !get().sidebar.hidden;
      layout({ ...get().sidebar, hidden });
      get().toast(
        hidden ? `Sidebar hidden — Lab keys still work · ${keyLabel('edit.toggleSidebar')} shows it` : 'Sidebar shown',
      );
    },

    // ---- the samplers ----------------------------------------------------------

    startSampling(kind) {
      const id = activeFrame(get());
      const frame = id ? data().frames[id] : undefined;
      if (!frame) return;
      // The base eyedropper starts on the rebate above the frame; Pick neutral mid-frame.
      const region = kind === 'base' ? onRebate(frame.layout?.corners ?? null) : around([0.5, 0.5], 0.1, 0.12);
      set({
        screen: 'detail',
        detailTab: kind === 'base' ? 'Base' : 'Lab',
        sampling: { kind, region, negative: true, zoom: 1, probe: null },
      });
      blurActive();
      void probe();
    },
    setRegion(region) {
      withRegion(region);
    },
    moveRegion(dx, dy, far) {
      const sampling = get().sampling;
      const by = KEY_STEP * (far ? FAR : 1);
      if (sampling) withRegion(moved(sampling.region, dx * by, dy * by));
    },
    resizeRegion(edge, out) {
      const sampling = get().sampling;
      if (sampling) withRegion(resized(sampling.region, edge, out ? KEY_STEP : -KEY_STEP));
    },
    toggleNegative() {
      const sampling = get().sampling;
      if (sampling?.kind === 'base') set({ sampling: { ...sampling, negative: !sampling.negative } });
    },
    zoomSampling(inwards) {
      const sampling = get().sampling;
      if (sampling?.kind === 'base') set({ sampling: { ...sampling, zoom: zoomed(sampling.zoom, inwards) } });
    },
    async applySampling() {
      const sampling = get().sampling;
      const id = activeFrame(get());
      if (!sampling || !id) return;
      latency.changed(id);
      if (!(await sample(sampling, id, true))) return;
      set({ sampling: null });
      const probe = sampling.probe;
      if (sampling.kind === 'base')
        get().toast(`Film base from frame ${data().frames[id]?.index}’s rebate, for every frame`);
      else get().toast(probe?.kind === 'neutral' ? `Neutral picked: ${colourText(probe.steps)}` : 'Neutral picked');
    },
    cancelSampling() {
      if (get().sampling) set({ sampling: null });
    },

    // ---- library -------------------------------------------------------------

    setLibView(libView) {
      set({ libView });
    },
    setLibSel(libSel) {
      set({ libSel });
    },
    setSort(sort) {
      query({ sort });
    },
    setSearch(search) {
      set({ libSel: 0 });
      query({ search });
    },
    setFilter(patch) {
      set({ libSel: 0 });
      query({ filters: { ...get().query.filters, ...patch } });
    },
    clearFilters() {
      query({ filters: NO_FILTERS, search: '' });
    },
    openSleeve(id, i) {
      set((s) => ({ sleeveOpen: id, libSel: i ?? s.libSel }));
    },
    closeSleeve() {
      set({ sleeveOpen: null });
    },
    async locate(id) {
      const r = data().rolls[id];
      if (!r) return;
      const missing = r.scans.filter((s) => data().offline[s.id]);
      for (const s of missing) await send({ type: 'checkScan', scan: s.id });
      const drives = [...new Set(missing.map((s) => driveOf(s.path)))].join(', ');
      const roll = data().rolls[id];
      if (roll && !isOffline(roll, data().offline)) get().toast(`Found ${drives} — roll is online`);
      else get().toast(`${drives} is still not connected`);
    },
    async libraryUndo() {
      const reply = await send({ type: 'libraryUndo' });
      if (reply?.type !== 'variantRestored') return;
      if (get().screen === 'roll') set({ rowSel: { scan: reply.scan, variant: reply.variant } });
      get().toast('Undo');
    },
    async libraryRedo() {
      if ((await send({ type: 'libraryRedo' }))?.type === 'variantDeleted') get().toast('Redo');
    },

    // ---- roll page -----------------------------------------------------------

    setRoll(id, patch, messages) {
      void send({ type: 'updateRollMeta', roll: id, patch }, messages);
    },
    setFormat(format) {
      const r = curRoll(get());
      if (!r) return;
      if (JSON.stringify(format) !== JSON.stringify(r.format))
        get().toast('Format changes the strip length — frames are re-cut');
      get().setRoll(r.id, { format });
    },
    setShotMode(mode) {
      const s = get();
      const r = curRoll(s);
      set({ shotMode: mode });
      if (r && mode === 'single' && r.shot.end) s.setRoll(r.id, { shot: { start: r.shot.start } });
    },
    setRowSel(rowSel) {
      set({ rowSel });
    },
    moveRow(delta) {
      const s = get();
      const rows = rollScans().flatMap((sc) => sc.variants.map((v) => ({ scan: sc.id, variant: v.id })));
      const i = rows.findIndex((x) => same(x, s.rowSel));
      const next = rows[Math.max(0, Math.min(rows.length - 1, i + delta))];
      if (next) set({ rowSel: next });
    },
    async setPick() {
      const s = get();
      const r = curRoll(s);
      const sel = s.rowSel;
      if (!r || !sel || same(sel, r.pick)) return;
      const { scan, variant } = variantOf(rollScans(), sel);
      if (await send({ type: 'setPick', roll: r.id, pick: sel }))
        s.toast(`${scan?.name} · ${variant?.name} is now the pick`);
    },
    async newVariant(from) {
      const s = get();
      const sel = s.rowSel;
      if (!sel) return;
      const reply = await send({
        type: 'createVariant',
        scan: sel.scan,
        from: from === 'duplicate' ? { type: 'duplicate', variant: sel.variant } : { type: 'auto' },
        name: null,
      });
      if (reply?.type !== 'variantCreated') return;
      const ref = { scan: sel.scan, variant: reply.variant };
      set({ rowSel: ref });
      const { scan, variant } = variantOf(rollScans(), ref);
      s.toast(`Added “${variant?.name}” to ${scan?.name}`);
    },
    askDelVar() {
      const s = get();
      const { scan } = variantOf(rollScans(), s.rowSel);
      if (!scan) return;
      if (scan.variants.length < 2) {
        s.toast(`${scan.name} has one variant — a scan needs at least one`);
        return;
      }
      set({ overlay: 'delVar' });
    },
    async delVar() {
      const s = get();
      const sel = s.rowSel;
      const { scan, variant } = variantOf(rollScans(), sel);
      if (!sel || !scan || !variant) return;
      const at = scan.variants.findIndex((v) => v.id === variant.id);
      if (!(await send({ type: 'deleteVariant', scan: scan.id, variant: variant.id }))) return;
      const left = rollScans().find((x) => x.id === scan.id)?.variants ?? [];
      const next = left[Math.max(0, at - 1)];
      set({ overlay: null, rowSel: next ? { scan: scan.id, variant: next.id } : null });
      s.toast(`Deleted “${variant.name}” · ${keyLabel('library.undo')} to undo`);
    },
    openSelVariant() {
      const s = get();
      if (s.rollId && s.rowSel) void s.openVariant(s.rollId, s.rowSel);
    },
    async removeCur() {
      const r = curRoll(get());
      if (!r) return;
      if (!(await send({ type: 'removeFromLibrary', target: { type: 'roll', roll: r.id } }))) return;
      set({ overlay: null, screen: 'library' });
      get().toast('Removed from library — files untouched');
    },
    setFormFocus(formFocus) {
      if (get().formFocus !== formFocus) set({ formFocus });
    },

    // ---- stock picker --------------------------------------------------------

    stockFocus(target) {
      set({ stock: { open: true, target, q: '', hi: 0, custom: null } });
    },
    stockQuery(q) {
      set((s) => ({ stock: { ...s.stock, q, hi: 0, open: true } }));
    },
    stockMove(delta, count) {
      set((s) => ({ stock: { ...s.stock, hi: Math.max(0, Math.min(count - 1, s.stock.hi + delta)) } }));
    },
    stockClose() {
      set((s) => ({ stock: { ...s.stock, open: false, custom: null } }));
    },
    stockPick(st) {
      const s = get();
      const r = curRoll(s);
      if (s.stock.target === 'roll') {
        if (r) s.setRoll(r.id, { stock: st });
      } else s.impSet({ stock: st });
      set((x) => ({ stock: { ...x.stock, open: false, q: '', custom: null } }));
      const notice = PROCESS_NOTICES[st.process];
      if (notice) s.toast(notice);
      blurActive();
    },
    stockCustom() {
      const name = get().stock.q.trim();
      set((s) => ({ stock: { ...s.stock, open: true, custom: { name, process: 'c41', iso: isoInName(name) } } }));
    },
    stockCustomSet(p) {
      set((s) => (s.stock.custom ? { stock: { ...s.stock, custom: { ...s.stock.custom, ...p } } } : {}));
    },
    async stockCustomAdd() {
      const draft = get().stock.custom;
      if (!draft) return;
      const iso = draft.iso ? Number(draft.iso) : undefined;
      const reply = await send({ type: 'addCustomStock', name: draft.name, process: draft.process, iso });
      if (reply?.type !== 'stock') return;
      get().stockPick(reply.stock);
      get().toast(`Added custom stock “${reply.stock.name}”`);
    },
    stockCustomCancel() {
      set((s) => ({ stock: { ...s.stock, custom: null } }));
    },

    // ---- date picker ---------------------------------------------------------

    dpOpen(t, field) {
      const dp = get().dp;
      if (dp && dp.t === t && dp.field === field) return;
      const v = dateValues(t);
      const d = parseDay(v[field]) ?? parseDay(v.from) ?? today();
      set({ dp: { t, field, month: d, hi: d } });
    },
    dpClose() {
      if (get().dp) set({ dp: null });
    },
    dpMove(days, months) {
      set((s) => {
        if (!s.dp) return {};
        let d = s.dp.hi;
        if (months) d = addMonths(d, months);
        if (days) d = addDays(d, days);
        return { dp: { ...s.dp, hi: d, month: d } };
      });
    },
    setDates(t, from, to) {
      if (t === 'imp') {
        get().impSet({ from, to });
        return;
      }
      const s = get();
      const r = curRoll(s);
      if (!r) return;
      const shot: ShotDates = {};
      const start = toIso(from);
      const end = isSingleDay(s, r) ? null : toIso(to);
      if (start) shot.start = start;
      if (end) shot.end = end;
      s.setRoll(r.id, { shot });
    },
    dpSet(t, field, value) {
      // A date half typed changes nothing yet; an empty field clears it.
      if (value.trim() && !parseDay(value)) {
        if (t === 'imp') get().impSet({ [field]: value });
        return;
      }
      const v = dateValues(t);
      get().setDates(t, field === 'from' ? value : v.from, field === 'to' ? value : v.to);
    },
    dpPick(d) {
      const s = get();
      const dp = s.dp;
      if (!dp) return;
      const v = dateValues(dp.t);
      const value = formatDay(d);
      if (dp.field === 'from') {
        const to = parseDay(v.to);
        s.setDates(dp.t, value, to && to < d ? '' : v.to);
        if (v.single) {
          set({ dp: null });
          blurActive();
          return;
        }
        // Picking the start moves on to the end field.
        set({ dp: { ...dp, field: 'to', hi: d, month: d } });
        focusById(IDS.dateInput(dp.t, 'to'));
      } else {
        const from = parseDay(v.from);
        // An end before the start swaps the two.
        if (from && d < from) s.setDates(dp.t, value, formatDay(from));
        else s.setDates(dp.t, v.from, value);
        set({ dp: null });
        blurActive();
      }
    },

    // ---- import --------------------------------------------------------------

    impSet(p) {
      set((s) => ({ imp: { ...s.imp, ...p } }));
    },
    async chooseFolder() {
      const path = await backend().platform.chooseFolder();
      if (path) await readFolder(path);
    },
    async chooseFlatFile() {
      const path = await backend().platform.chooseRaw(data().catalog.rawExtensions);
      if (path) get().impSet({ flat: 'file', flatFile: path });
    },
    async dropFolder(path) {
      const s = get();
      if (s.screen === 'import' && s.imp.step === 4) {
        // Not while an import is under way; after one, a new import.
        if (!importProgress(s.imp, data().imports).finished) return;
        s.goImport();
      } else if (s.screen === 'import') s.impSet({ step: 0 });
      else s.goImport();
      await readFolder(path);
    },
    async impNext() {
      const s = get();
      const im = s.imp;
      if (im.step === 0 && !im.listing) return s.chooseFolder();
      if (im.step < 3) return s.impSet({ step: im.step + 1 });
      if (im.step === 3 && im.flat === 'file' && !im.flatFile) return s.chooseFlatFile();
      if (im.step === 3) return startImport();
      if (im.step === 4 && importProgress(im, data().imports).finished) return finishImport();
    },
    impPrev() {
      const im = get().imp;
      if (im.step > 0 && im.step < 4) get().impSet({ step: im.step - 1 });
    },

    async setPreference(control, op) {
      await send({ type: 'setPreference', control, op });
    },

    // ---- overlays ------------------------------------------------------------

    setOverlay(overlay) {
      set({ overlay });
    },
    openExport() {
      const s = get();
      if (s.screen === 'library') {
        const lib = libList();
        const r = lib[Math.min(s.libSel, lib.length - 1)];
        if (!r) return;
        set({ rollId: r.id });
      } else {
        const r = curRoll(s);
        const offline = onScan(s) ? !!data().open?.offline : !!r && isOffline(r, data().offline);
        if (offline) {
          s.toast(OFFLINE.export);
          return;
        }
      }
      set({ overlay: 'export' });
    },
    doExport(all) {
      const s = get();
      const target = exportTarget(s);
      set({ overlay: null });
      if (target) s.toast(`Exporting ${exportCount(target.states, all)} frames → ${target.path}/export`);
    },
    openPalette() {
      set({ palette: { open: true, q: '', hi: 0 }, overlay: null });
    },
    closePalette() {
      set((s) => ({ palette: { ...s.palette, open: false } }));
    },
    setPaletteQuery(q) {
      set((s) => ({ palette: { ...s.palette, q, hi: 0 } }));
    },
    setPaletteHi(hi) {
      set((s) => ({ palette: { ...s.palette, hi } }));
    },
  };
});

// Record every page change so Esc can return to the page the user came from.
useApp.subscribe((s, prev) => {
  if (s.screen === prev.screen && s.rollId === prev.rollId) return;
  if (!popping) {
    navHistory.push({ screen: prev.screen, rollId: prev.rollId, view: prev.view });
    if (navHistory.length > 50) navHistory.shift();
  }
  popping = false;
});

// A sampler belongs to its frame and its tab: moving to another frame, tab
// or page closes it, as Esc does.
const SAMPLER_TAB = { base: 'Base', neutral: 'Lab' } as const satisfies Record<Sampling['kind'], DetailTab>;
useApp.subscribe((s, prev) => {
  if (!s.sampling) return;
  if (s.screen !== 'detail' || s.active !== prev.active || s.detailTab !== SAMPLER_TAB[s.sampling.kind])
    useApp.setState({ sampling: null });
});

/** Forget the session's UI: back to the library (tests, and a new session). */
export function resetUi() {
  clearTimeout(toastTimer);
  navHistory.length = 0;
  popping = false;
  useApp.setState(initialState());
}
