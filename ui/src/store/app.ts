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
  PasteGroup,
  Control,
  VariantView,
  ExportPlan,
  JobView,
  NamePreview,
  Filters,
  FolderListing,
  Format,
  FrameState,
  ImportTarget,
  LabControl,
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
} from '../backend/contract.gen';
import { addDays, addMonths, formatDay, parseDay, showDay, showTime, toIso } from '../domain/dates';
import { cancelledToast, canReveal, isActive, startedToast } from '../domain/exportJobs';
import { NOTES } from '../domain/exportPlan';
import { insertToken, tokenList, type TokenListState } from '../domain/template';
import type { NamedFormat } from '../domain/formats';
import { DEFAULT_QUERY, NO_FILTERS } from '../domain/library';
import { scansOf, variantOf } from '../domain/rolls';
import { selfTestToast } from '../domain/preview';
import { nextOpen } from '../domain/states';
import { catalogStock, PROCESS_NOTICES } from '../domain/stocks';
import type { DetailTab, LibView, ReviewMode, Screen, Surround } from '../domain/types';
import type { Zoom } from '../domain/zoom';
import { selfTest } from '../gpu/selftest';
import { clipboardLabel } from '../keys/clipboardKeys';
import { keyLabel } from '../keys/describe';
import { fileIn } from '../lib/paths';
import { useData, type DataState } from './data';
import { blurActive, focusById, IDS } from './dom';
import { errorText, OFFLINE, type Messages } from './messages';
import { copiedText, PASTE_ALL, pastedText } from '../domain/paste';
import { MODE_TAB, modeActions, type EditMode, type ModeActions } from './mode';
import { clampWidth, loadSidebar, saveSidebar, type SidebarLayout } from './persist';
import { relinkActions, type RelinkActions, type RelinkState } from './relink';
import { setupActions, type SetupActions, type SetupState } from './setups';
import { zoomActions, type ZoomActions } from './zoom';

export type Overlay =
  | 'keys'
  | 'export'
  | 'remove'
  | 'removeScan'
  | 'delVar'
  | 'prefs'
  | 'setups'
  | 'confirmSetup'
  | 'relinkNotice'
  | 'relinkError'
  | 'paste'
  | 'queue'
  | 'quit'
  | null;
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

export interface AppState extends SetupState, RelinkState {
  screen: Screen;
  /** Where Import was opened from, for its back button. */
  from: Screen;
  /** The roll on the roll page, or open in Review and Edit. */
  rollId: RollId | null;
  /** The variant Review and Edit show. */
  view: VariantRef | null;
  /** The cursor: the active frame's position in the open scan, from 0. */
  active: number;

  /** The paste dialog's choice of groups (FR-ROLL-02). */
  pasteChoice: PasteGroup[] | null;
  libView: LibView;
  libSel: number;
  /** The library list's inner width: how many sleeve pages fit across. */
  libWidth: number;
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
  /** A mode open in Edit: a sampler, crop mode or the frame's corners. */
  mode: EditMode | null;
  /** Edit's zoom (FR-VIEW-03): fit or a scale, and the view's centre on the frame. */
  zoom: Zoom;
  centre: [number, number];

  /** The roll page's selected scan and variant. */
  rowSel: VariantRef | null;
  /** The selected variant's own settings: the roll page's Conversion section (FR-LIB-13). */
  rollVariant: VariantView | null;
  /** A variant being renamed on the roll page, and the name so far. */
  renaming: (VariantRef & { text: string }) | null;
  /** The roll page's Single day / Range switch, until the dates say. */
  shotMode: 'single' | 'range' | null;
  formFocus: boolean;
  stock: StockPickerState;
  dp: DatePickerState | null;
  imp: ImportState;

  overlay: Overlay;
  /** What the export dialog shows: the core's plan (FR-LAB-12). */
  exportPlan: ExportPlan | null;
  /** The export dialog's settings are open (v7's Settings ▸, `S`). */
  exportSettingsOpen: boolean;
  /** The export queue's chosen job, by its place in the list. */
  queueSel: number;
  /** A finished export's toast (v7's ExportToast): the job as it ended. */
  exportToast: JobView | null;
  /** The Export tab's preview of the frame on show: its file name, and where it goes. */
  namePreview: NamePreview | null;
  /**
   * The file name field being typed in (v7's TemplateField): its text and
   * caret, the token list's choice, and whether Esc closed the list.
   */
  templateEdit: { text: string; caret: number; hi: number; list: TokenListState };
  palette: { open: boolean; q: string; hi: number };
  toastMsg: string | null;
}

export interface Actions extends ModeActions, ZoomActions, SetupActions, RelinkActions {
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
  /** A Lab step on the active frame; `held`: its key is held down. */
  step(k: LabControl, direction: 1 | -1, coarse: boolean, held?: boolean): void;
  accept(): void;
  toggleAccept(): void;
  acceptStrip(): Promise<void>;
  applyRemaining(): Promise<void>;
  copyPrev(): void;
  /** Copy: the active frame's settings, kept to paste (FR-ROLL-01). */
  copySettings(): Promise<void>;
  /** Paste onto the active frame: these groups, or the last ones (FR-ROLL-02). */
  pasteSettings(groups?: PasteGroup[]): Promise<void>;
  /** Paste, choosing what: the dialog, on the last choice. */
  openPaste(): void;
  togglePasteGroup(group: PasteGroup): void;
  /** Every correction off but the geometry: the steps, the levels back to auto, the fine-tune gone. */
  resetCorrections(): void;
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
  /** Detect frame again: the active frame back on the corners detection found. */
  detectAgain(): Promise<void>;
  /** The crop back to the detected frame's largest. */
  resetCrop(): void;
  /** Fine-tune on, or off: off puts the points back. */
  setFineTune(on: boolean): void;
  setClipping(on: boolean): void;
  setSidebarWidth(w: number): void;
  toggleSidebar(): void;

  // library
  setLibView(v: LibView): void;
  setLibSel(i: number): void;
  setLibWidth(width: number): void;
  setSort(s: Sort): void;
  setSearch(q: string): void;
  setFilter(patch: Partial<Filters>): void;
  clearFilters(): void;
  openSleeve(id: RollId, i?: number): void;
  closeSleeve(): void;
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
  /** Review and Edit's Ctrl ⇧ D: a copy of the variant on show, which is shown then. */
  duplicateOpen(): Promise<void>;
  askDelVar(): void;
  delVar(): Promise<void>;
  /** The selected variant's settings, read again: when the selection changes. */
  loadRollVariant(): Promise<void>;
  /** One of the selected variant's own settings, changed from the roll page. */
  rollControl(control: Control, op: Op): Promise<void>;
  /** Rename the selected variant in place (R, F2). */
  startRename(): void;
  setRenameText(text: string): void;
  commitRename(): Promise<void>;
  cancelRename(): void;
  /** Remove the selected scan from the library (⇧⌫): asks first. */
  askRemoveScan(): void;
  removeScan(): Promise<void>;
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
  /** Run the GPU self-test and report it (FR-VIEW-05); `announce` says how it went. */
  selfTest(announce?: boolean): Promise<void>;

  // overlays
  setOverlay(o: Overlay): void;
  /**
   * The export dialog for the whole roll, or the frame on show
   * (`Ctrl+Shift+E`); `settings`, with its settings open (the palette's
   * "Export settings…").
   */
  openExport(scope?: 'roll' | 'frame', settings?: boolean): Promise<void>;
  doExport(all: boolean): void;
  /** The name the template gives the frame on show, and where it would go (the Export tab). */
  refreshNamePreview(): Promise<void>;
  /** The file name field gets focus: typing starts from the template as set. */
  beginTemplateEdit(text: string, caret: number): void;
  /** The file name field's text and caret, as typed: the template is set to it. */
  editTemplate(text: string, caret: number): void;
  /** The field's caret moved: the token list follows it. */
  moveTemplateCaret(caret: number): void;
  tokenMove(delta: number): void;
  /** A token into the template at the caret: `name` (a chip), or the token list's choice. */
  insertTemplateToken(name?: string): void;
  /** Ctrl Space: every token, at the caret. */
  openTokenList(): void;
  closeTokenList(): void;
  /** "Choose…": a folder to export into (FR-EXP-10), through the system's picker. */
  chooseExportFolder(): Promise<void>;
  /** The dialog's plan again: its settings or scope changed. */
  replanExport(): Promise<void>;
  /** `F`: the whole roll ↔ the frame on show. */
  switchExportScope(): void;
  toggleExportSettings(): void;
  /** What a blocked export's button does: fix the file name, or choose a folder. */
  exportBlockAction(): Promise<void>;
  /** The export queue (`Ctrl J`), open or closed. */
  toggleQueue(): void;
  queueMove(delta: number): void;
  /** Cancel a job, the queue's chosen one or `job`: the frames written stay. */
  cancelJob(job?: number): Promise<void>;
  /** Show a job's folder in the file manager: the chosen one's, or `job`'s. */
  revealJob(job?: number): Promise<void>;
  clearJobs(): Promise<void>;
  showExportToast(job: JobView): void;
  /** Quit: while an export runs, ask first (v7's QuitWhileExporting). */
  askQuit(): void;
  /** Cancel every export, then quit. */
  confirmQuit(): Promise<void>;
  openPalette(): void;
  closePalette(): void;
  setPaletteQuery(q: string): void;
  setPaletteHi(hi: number): void;
}

export type Store = AppState & Actions;

// ---- selectors ---------------------------------------------------------------

const data = () => useData.getState();

/** How soon a Lab step must follow the last on the same control to join its run (one step to undo). */
const RUN_MS = 1000;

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
export function exportSubject(s: AppState): VariantRef | null {
  const d = data();
  if (onScan(s) && d.open) return { scan: d.open.scan.id, variant: d.open.variant.meta.id };
  return curRoll(s)?.pick ?? null;
}

// ---- module-level effects ------------------------------------------------------

let toastTimer: ReturnType<typeof setTimeout> | undefined;
let exportToastTimer: ReturnType<typeof setTimeout> | undefined;
/** How long a finished export's toast stays (v7). */
export const EXPORT_TOAST_MS = 9000;

/** Whether any export is running or waiting. */
export const exporting = (jobs: readonly JobView[]) => jobs.some(isActive);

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
    /** Its stages (FR-IMP-04): frames read, found on their captures, rendered. */
    detected: p?.detected ?? 0,
    rendered: p?.rendered ?? 0,
    /** Frames detection was unsure of (FR-GEO-01). */
    check: p?.check ?? [],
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
  libWidth: typeof window === 'undefined' ? 1440 : window.innerWidth,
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
  mode: null,
  zoom: 'fit',
  centre: [0.5, 0.5],
  setupLib: null,
  relink: null,
  pasteChoice: null,
  pendingSetup: null,
  rowSel: null,
  rollVariant: null,
  renaming: null,
  shotMode: null,
  formFocus: false,
  stock: { open: false, q: '', hi: 0, target: 'roll', custom: null },
  dp: null,
  imp: initialImport(),
  overlay: null,
  exportPlan: null,
  exportSettingsOpen: false,
  queueSel: 0,
  exportToast: null,
  namePreview: null,
  templateEdit: { text: '', caret: 0, hi: 0, list: 'typed' },
  palette: { open: false, q: '', hi: 0 },
  toastMsg: null,
});

export const useApp = create<Store>()((set, get) => {
  /** The last Lab step sent, while a run of them can go on. */
  let lastStep: { frame: string; control: LabControl; at: number } | null = null;

  /**
   * Send a command. Resolves with its reply once the data has caught up, or
   * with null after telling the user why the backend refused it.
   */
  const send = async (command: Command, messages?: Messages): Promise<Reply | null> => {
    // Anything but a Lab step ends a run of them.
    if (command.type !== 'applyAction' || command.action.type !== 'step') lastStep = null;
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

  const layout = (s: SidebarLayout) => {
    set({ sidebar: s });
    saveSidebar(s);
  };

  /** Write the cursor through, so reopening the scan returns to it (FR-DATA-04). */
  const reportCursor = () => {
    const frame = activeFrame(get());
    if (frame) void send({ type: 'setActiveFrame', frame });
  };

  /**
   * A frame accepted or skipped (FR-LAB-06). In Edit, where frames are
   * corrected one at a time, the next frame comes up at once, so a key
   * pressed straight after acts on it; refused, the frame comes back
   * (unless the user has moved on since). Review decides in place, the
   * strip in view.
   */
  const decided = async (action: Action, moves: boolean) => {
    const before = get();
    const reply = act(action); // for this frame, taken now
    if (!moves || before.screen !== 'detail') return void (await reply);
    before.go(before.active + 1);
    const next = get().active;
    if (!(await reply) && next !== before.active && get().active === next) get().go(before.active);
  };

  const rollScans = () => {
    const r = curRoll(get());
    return r ? scansOf(r, data().setups, data().flats) : [];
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
      const { scan, variant } = variantOf(scansOf(r, data().setups, data().flats), r.pick);
      if (scan && variant) await get().openVariant(id, { scan: scan.id, variant: variant.id }, frame);
    },
    async openVariant(id, ref, frame) {
      // Frames are matched across a roll's scans and variants by number
      // (FR-VER-04): switching from the roll's open one to another keeps the
      // frame, even by way of the roll page.
      const was = openRef();
      const switching = !!was && !same(was, ref) && !!data().rolls[id]?.scans.some((e) => e.id === was.scan);
      frame ??= switching ? get().active : undefined;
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
      const scans = scansOf(r, data().setups, data().flats);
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

    step(k, direction, coarse, held = false) {
      // A run: one control's steps on one frame, its key held or pressed
      // again quickly. The backend makes it one step to undo.
      const frame = activeFrame(get());
      const now = Date.now();
      const run =
        !!frame && lastStep?.frame === frame && lastStep.control === k && (held || now - lastStep.at < RUN_MS);
      void act({
        type: 'step',
        control: k,
        direction: direction > 0 ? 'increase' : 'decrease',
        coarse,
        ...(run ? { run: true } : {}),
      });
      lastStep = frame ? { frame, control: k, at: now } : null;
    },
    // Accept and skip act on the active frame in place; moving is always its own key.
    accept() {
      void decided({ type: 'accept' }, true);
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
    async copySettings() {
      const frame = activeFrame(get());
      if (!frame || !(await send({ type: 'copySettings', frame }))) return;
      const index = data().clipboard?.index ?? get().active + 1;
      get().toast(copiedText(index, clipboardLabel('paste'), keyLabel('frame.pasteChoose')));
    },
    async pasteSettings(groups) {
      const frame = activeFrame(get());
      const copied = data().clipboard;
      if (!copied) {
        set({ overlay: null });
        get().toast(errorText({ type: 'nothingCopied' }) ?? '');
        return;
      }
      const chosen = groups ?? copied.groups;
      if (!chosen.length) {
        get().toast('Nothing chosen to paste');
        return;
      }
      if (!frame || !(await send({ type: 'paste', frames: [frame], groups: chosen }))) return;
      set({ overlay: null, pasteChoice: null });
      get().toast(pastedText(get().active + 1, chosen));
    },
    openPaste() {
      set({ overlay: 'paste', pasteChoice: data().clipboard?.groups ?? [...PASTE_ALL] });
    },
    togglePasteGroup(group) {
      const choice = get().pasteChoice ?? [];
      set({ pasteChoice: choice.includes(group) ? choice.filter((g) => g !== group) : [...choice, group] });
    },
    resetCorrections() {
      void act({ type: 'resetCorrections' });
    },
    skip() {
      // Unskipping stays: the frame is open to work on.
      const id = activeFrame(get());
      void decided({ type: 'toggleSkip' }, !!id && data().frames[id]?.edit.state !== 'skipped');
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
    async detectAgain() {
      const frame = activeFrame(get());
      if (!frame) return;
      const reply = await send({ type: 'detectAgain', frames: [frame] });
      const index = data().frames[frame]?.index;
      if (reply?.type === 'changed')
        get().toast(reply.frames ? `Frame ${index} detected again` : `Frame ${index} is on its detected corners`);
    },
    resetCrop() {
      void act({ type: 'resetCrop' });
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

    // ---- Edit's zoom ------------------------------------------------------------

    ...zoomActions({ state: () => get(), set: (p) => set(p) }),

    // ---- the scan-setup library -----------------------------------------------

    ...setupActions({
      state: () => get(),
      set: (p) => set(p),
      send,
      toast: (msg) => get().toast(msg),
      impSet: (p) => get().impSet(p),
      scan(scan) {
        const roll = Object.values(data().rolls).find((r) => r.scans.some((e) => e.id === scan));
        const entry = roll?.scans.find((e) => e.id === scan);
        if (!entry) return null;
        return {
          folder: entry.path,
          frames: entry.summary?.frames.length ?? 0,
          variants: entry.summary?.variants.length ?? 1,
        };
      },
    }),

    ...relinkActions({
      state: () => get(),
      set: (p) => set(p),
      toast: (msg) => get().toast(msg),
      importInto(roll, path) {
        get().goImport('existing', roll);
        void readFolder(path);
      },
    }),

    // ---- Edit's modes ----------------------------------------------------------

    ...modeActions({
      mode: () => get().mode,
      // A mode opens on the whole frame: the view fits.
      setMode: (mode, also) =>
        set({
          mode,
          ...(mode && !get().mode ? { zoom: 'fit' as const, centre: [0.5, 0.5] as [number, number] } : {}),
          ...also,
        }),
      frame: () => activeFrame(get()),
      send,
      act,
      toast: (msg) => get().toast(msg),
    }),

    // ---- library -------------------------------------------------------------

    setLibView(libView) {
      set({ libView });
    },
    setLibSel(libSel) {
      set({ libSel });
    },
    setLibWidth(libWidth) {
      if (libWidth !== get().libWidth) set({ libWidth });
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
      const source = variantOf(rollScans(), sel).variant;
      const ref = { scan: sel.scan, variant: reply.variant };
      set({ rowSel: ref });
      const { scan, variant } = variantOf(rollScans(), ref);
      s.toast(
        from === 'duplicate'
          ? `Duplicated “${source?.name}” as “${variant?.name}”`
          : `Added “${variant?.name}” to ${scan?.name}`,
      );
    },
    async duplicateOpen() {
      const s = get();
      const open = data().open;
      if (!open || !s.rollId) return;
      const reply = await send({
        type: 'createVariant',
        scan: open.scan.id,
        from: { type: 'duplicate', variant: open.variant.meta.id },
        name: null,
      });
      if (reply?.type !== 'variantCreated') return;
      const source = open.variant.meta.name;
      await s.openVariant(s.rollId, { scan: open.scan.id, variant: reply.variant });
      s.toast(`Duplicated “${source}” as “${data().open?.variant.meta.name}” — now working on the copy`);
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
    async loadRollVariant() {
      const sel = get().rowSel;
      // An offline scan has nothing to show.
      const reply = sel
        ? await send({ type: 'getVariant', ...sel }, { offline: null, notLoaded: null, notFound: null })
        : null;
      if (same(get().rowSel, sel)) set({ rollVariant: reply?.type === 'variant' ? reply.variant : null });
    },
    async rollControl(control, op) {
      const sel = get().rowSel;
      if (!sel) return;
      const reply = await send({ type: 'variantControl', ...sel, control, op });
      if (reply?.type === 'variant' && same(get().rowSel, sel)) set({ rollVariant: reply.variant });
    },
    startRename() {
      const s = get();
      const { variant } = variantOf(rollScans(), s.rowSel);
      if (!s.rowSel || !variant) return;
      set({ renaming: { ...s.rowSel, text: variant.name } });
      // The name, ready to be typed over.
      setTimeout(() => {
        const el = document.getElementById(IDS.renameInput);
        if (el instanceof HTMLInputElement) {
          el.focus();
          el.select();
        }
      }, 0);
    },
    setRenameText(text) {
      const r = get().renaming;
      if (r) set({ renaming: { ...r, text } });
    },
    async commitRename() {
      const r = get().renaming;
      if (!r) return;
      set({ renaming: null });
      const old = variantOf(rollScans(), r).variant?.name;
      const name = r.text.trim();
      // An empty or unchanged name changes nothing.
      if (!name || name === old) return;
      if (await send({ type: 'renameVariant', scan: r.scan, variant: r.variant, name }))
        get().toast(`Renamed “${old}” to “${name}”`);
    },
    cancelRename() {
      set({ renaming: null });
    },
    askRemoveScan() {
      const s = get();
      const r = curRoll(s);
      if (!r || !s.rowSel) return;
      // A roll's only scan: removing it removes the roll, which asks as such.
      set({ overlay: r.scans.length > 1 ? 'removeScan' : 'remove' });
    },
    async removeScan() {
      const s = get();
      const scans = rollScans();
      const at = scans.findIndex((x) => x.id === s.rowSel?.scan);
      const scan = scans[at];
      if (!scan) return;
      if (!(await send({ type: 'removeFromLibrary', target: { type: 'scan', scan: scan.id } }))) return;
      const left = rollScans();
      const next = left[Math.min(at, left.length - 1)];
      set({ overlay: null, rowSel: next?.variants[0] ? { scan: next.id, variant: next.variants[0].id } : null });
      s.toast(`Removed ${scan.name} from the library — its files are untouched`);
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

    async selfTest(announce = false) {
      const patches = await send({ type: 'gpuFixtures' });
      if (patches?.type !== 'gpuFixtures') return;
      await send({ type: 'reportGpu', report: selfTest(patches) });
      if (announce) get().toast(selfTestToast(useData.getState().preview));
    },
    async setPreference(control, op) {
      await send({ type: 'setPreference', control, op });
    },

    // ---- overlays ------------------------------------------------------------

    setOverlay(overlay) {
      // Closing the library or its confirmation forgets what they were doing.
      set({
        overlay,
        ...(overlay === 'setups' || overlay === 'confirmSetup' ? {} : { setupLib: null, pendingSetup: null }),
      });
    },
    async openExport(scope = 'roll', settings = false) {
      const s = get();
      if (s.screen === 'library') {
        const lib = libList();
        const r = lib[Math.min(s.libSel, lib.length - 1)];
        if (!r) return;
        set({ rollId: r.id });
      }
      const subject = exportSubject(get());
      if (!subject) return;
      const frame = activeFrame(get());
      const planScope = scope === 'frame' && onScan(get()) && frame ? { type: 'frame' as const, frame } : { type: 'roll' as const };
      // The core plans it (FR-LAB-12): an offline roll gets no dialog.
      const reply = await send({ type: 'planExport', ...subject, scope: planScope }, { offline: OFFLINE.export });
      if (reply?.type !== 'exportPlan') return;
      if (reply.plan.blocked?.type === 'offline') {
        get().toast(OFFLINE.export);
        return;
      }
      set((s) => ({ exportPlan: reply.plan, overlay: 'export', exportSettingsOpen: settings || s.exportSettingsOpen }));
    },
    async replanExport() {
      const plan = get().exportPlan;
      if (!plan || get().overlay !== 'export') return;
      const reply = await send(
        { type: 'planExport', scan: plan.scan, variant: plan.variant, scope: plan.scope },
        { offline: OFFLINE.export },
      );
      if (reply?.type === 'exportPlan' && get().overlay === 'export') set({ exportPlan: reply.plan });
    },
    switchExportScope() {
      const plan = get().exportPlan;
      if (!plan || !onScan(get())) return;
      void get().openExport(plan.scope.type === 'frame' ? 'roll' : 'frame');
    },
    toggleExportSettings() {
      set((s) => ({ exportSettingsOpen: !s.exportSettingsOpen }));
    },
    async exportBlockAction() {
      const block = get().exportPlan?.blocked;
      if (!block) return;
      if (block.type === 'template') {
        set({ exportSettingsOpen: true });
        // Once it's drawn.
        setTimeout(() => document.querySelector<HTMLElement>('[data-ctl="exportTemplate"]')?.focus(), 0);
      } else if (block.type === 'noFolder' || block.type === 'notWritable') {
        // The plan follows the preference (below).
        await get().chooseExportFolder();
      }
    },
    toggleQueue() {
      // Open, it says what the finished export's toast said.
      set((s) => (s.overlay === 'queue' ? { overlay: null } : { overlay: 'queue', queueSel: 0, exportToast: null }));
    },
    queueMove(delta) {
      const n = data().exports.length;
      if (n) set((s) => ({ queueSel: Math.max(0, Math.min(n - 1, s.queueSel + delta)) }));
    },
    async cancelJob(id) {
      const job = id === undefined ? data().exports[get().queueSel] : data().exports.find((j) => j.job === id);
      if (job && isActive(job)) await send({ type: 'cancelJob', job: job.job });
    },
    async revealJob(id) {
      const job = id === undefined ? data().exports[get().queueSel] : data().exports.find((j) => j.job === id);
      if (job && canReveal(job)) await backend().platform.reveal(job.title.destination);
    },
    async clearJobs() {
      await send({ type: 'clearJobs' });
      set({ queueSel: 0 });
    },
    showExportToast(job) {
      clearTimeout(exportToastTimer);
      set({ exportToast: job });
      exportToastTimer = setTimeout(() => set({ exportToast: null }), EXPORT_TOAST_MS);
    },
    askQuit() {
      if (exporting(data().exports)) set({ overlay: 'quit' });
      else void backend().platform.quit();
    },
    async confirmQuit() {
      await send({ type: 'cancelAll' });
      await backend().platform.quit();
    },
    async doExport(all) {
      const s = get();
      const plan = s.exportPlan;
      if (!plan) return;
      // Blocked, ↵ and A do what its button says (v7's ExportBlocked).
      if (plan.blocked) return s.exportBlockAction();
      const offer = all ? plan.offers.find((o) => o.offer.type === 'all') : plan.offers[0];
      if (!offer) {
        if (!all) s.toast(NOTES.everySkipped);
        return;
      }
      set({ overlay: null });
      const busy = exporting(data().exports);
      // The core queues it (FR-EXP-05); the queue's progress comes as `exports` events.
      const reply = await send({ type: 'export', scan: plan.scan, variant: plan.variant, offer: offer.offer });
      if (reply?.type === 'exportStarted') get().toast(startedToast(offer.count, plan.destination ?? '', busy, keyLabel('queue.toggle')));
    },
    async refreshNamePreview() {
      const frame = activeFrame(get());
      if (!frame) return;
      const reply = await send({ type: 'namePreview', frame }, { noOpenScan: null, notFound: null });
      if (reply?.type === 'namePreview') set({ namePreview: reply.preview });
    },
    beginTemplateEdit(text, caret) {
      set({ templateEdit: { text, caret, hi: 0, list: 'typed' } });
    },
    editTemplate(text, caret) {
      set({ templateEdit: { text, caret, hi: 0, list: 'typed' } });
      void get().setPreference('exportTemplate', { type: 'set', value: text });
    },
    moveTemplateCaret(caret) {
      set((s) => (s.templateEdit.caret === caret ? s : { templateEdit: { ...s.templateEdit, caret, hi: 0 } }));
    },
    tokenMove(delta) {
      const e = get().templateEdit;
      const n = tokenList(e.text, e.caret, data().catalog.tokens, e.list)?.matches.length ?? 0;
      if (n) set({ templateEdit: { ...e, hi: (e.hi + delta + n) % n } });
    },
    insertTemplateToken(name) {
      const e = get().templateEdit;
      const chosen = name ?? tokenList(e.text, e.caret, data().catalog.tokens, e.list)?.matches[e.hi]?.name;
      if (!chosen) return;
      const r = insertToken(e.text, e.caret, chosen);
      get().editTemplate(r.text, r.caret);
    },
    openTokenList() {
      set((s) => ({ templateEdit: { ...s.templateEdit, hi: 0, list: 'all' } }));
    },
    closeTokenList() {
      set((s) => ({ templateEdit: { ...s.templateEdit, list: 'closed' } }));
    },
    async chooseExportFolder() {
      const folder = await backend().platform.chooseExportFolder();
      if (!folder) return;
      await get().setPreference('exportFolder', { type: 'set', value: folder });
      await get().setPreference('exportDestination', { type: 'set', value: 'folder' });
      void get().refreshNamePreview();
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

// The crop box sits on its frame's geometry: when that changes under it,
// whatever changed it (a straighten, a turn, new corners, an undo), the box
// is fitted to the picture again.
useData.subscribe((d, prev) => {
  const id = activeFrame(useApp.getState());
  const [before, after] = id ? [prev.frames[id]?.edit.geometry, d.frames[id]?.edit.geometry] : [];
  if (before && after && before !== after) useApp.getState().geometryChanged(before, after);
});

// A mode belongs to its frame and its tab: moving to another frame, tab or
// page closes it, as Esc does.
useApp.subscribe((s, prev) => {
  if (!s.mode) return;
  if (s.screen !== 'detail' || s.active !== prev.active || s.detailTab !== MODE_TAB[s.mode.kind])
    useApp.setState({ mode: null });
});

// A job that has just finished says so (v7's ExportToast); a cancelled one,
// in a plain toast.
useData.subscribe((d, prev) => {
  if (d.exports === prev.exports) return;
  const before = new Map(prev.exports.map((j) => [j.job, j.state.type]));
  for (const job of d.exports) {
    const was = before.get(job.job);
    if (was !== 'running' && was !== 'waiting') continue;
    if (job.state.type === 'done') useApp.getState().showExportToast(job);
    else if (job.state.type === 'cancelled') useApp.getState().toast(cancelledToast(job));
  }
});

// The export dialog follows the settings: changed in it, or anywhere else.
useData.subscribe((d, prev) => {
  if (d.preferenceValues !== prev.preferenceValues && useApp.getState().overlay === 'export')
    void useApp.getState().replanExport();
});

/** Forget the session's UI: back to the library (tests, and a new session). */
export function resetUi() {
  clearTimeout(toastTimer);
  clearTimeout(exportToastTimer);
  navHistory.length = 0;
  popping = false;
  useApp.setState(initialState());
}
