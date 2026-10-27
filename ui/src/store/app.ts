// UI state and actions. What's on screen, the cursor, the layout, overlays,
// pickers, the palette and the library query being typed are the UI's own.
// Everything about rolls, scans and frames is the backend's (SPEC §9.3):
// actions send it commands, and the data comes back through `useData`.
// The behaviour follows the Claude Design prototype (v3, and v6 for Edit).
//
// One store, in slices: this file assembles them and keeps what they share
// (the screen and navigation, the cursor and the frame actions, Review and
// Edit's view and Edit's sidebar). The slices are export, import, the
// pickers, the library, the roll page and the palette, beside Edit's modes,
// zoom, the setups, the named libraries (recipes, export presets) and relink.
import { create } from 'zustand';
import { backend, CommandFailure } from '../backend';
import * as latency from '../backend/latency';
import type {
  Action,
  Request,
  PasteGroup,
  Control,
  FrameState,
  LabControl,
  Op,
  Pick as VariantRef,
  Reply,
  RollEntry,
  RollId,
} from '../backend/contract.gen';
import { cancelledToast, isActive } from '../domain/exportJobs';
import { sameVariant, scansOf, variantOf } from '../domain/rolls';
import { selfTestToast } from '../domain/preview';
import { nextOpen } from '../domain/states';
import type { DetailTab, ReviewMode, Screen, Surround } from '../domain/types';
import type { Zoom } from '../domain/zoom';
import { selfTest } from '../gpu/selftest';
import { clipboardLabel } from '../keys/clipboardKeys';
import { keyLabel } from '../keys/describe';
import { useData } from './data';
import { errorText, OFFLINE, type Messages } from './messages';
import { copiedText, PASTE_ALL, pastedText } from '../domain/paste';
import { exportActions, initialExport, stopExportToast, type ExportActions, type ExportState } from './export';
import { failureActions, initialFailure, type FailureActions, type FailureState } from './failure';
import { helpActions, initialHelp, type HelpActions, type HelpState } from './help';
import { importActions, initialImport, type ImportActions, type ImportState } from './import';
import { initialLibrary, libList, libraryActions, type LibraryActions, type LibraryState } from './library';
import { MODE_TAB, modeActions, type EditMode, type ModeActions } from './mode';
import { initialPalette, paletteActions, type PaletteActions, type PaletteState } from './palette';
import { clampWidth, loadSidebar, saveSidebar, type SidebarLayout } from './persist';
import { initialPickers, pickerActions, type PickerActions, type PickerState } from './pickers';
import { relinkActions, type RelinkActions, type RelinkState } from './relink';
import { initialRemap, remapActions, type RemapActions, type RemapState } from './remap';
import { initialNamed, namedActions, type NamedActions, type NamedState } from './named';
import { presetActions, type PresetActions } from './presets';
import { recipeActions, type RecipeActions } from './recipes';
import { initialRoll, isSingleDay, rollActions, type RollActions, type RollState } from './roll';
import { setupActions, type SetupActions, type SetupState } from './setups';
import {
  initialSelection,
  selectedFrames,
  selectedRange,
  selectionActions,
  type SelectionActions,
  type SelectionState,
} from './selection';
import { initialSheet, sheetActions, type SheetActions, type SheetState } from './sheet';
import { initialSuggest, suggestActions, type SuggestActions, type SuggestState } from './suggest';
import { initialUpdates, updatesActions, type UpdatesActions, type UpdatesState } from './updates';
import { zoomActions, type ZoomActions } from './zoom';

export type Overlay =
  | 'keys'
  | 'export'
  | 'remove'
  | 'removeScan'
  | 'startOver'
  | 'delVar'
  | 'prefs'
  | 'keymap'
  | 'help'
  | 'guide'
  | 'welcome'
  | 'licences'
  | 'whatsNew'
  | 'setups'
  | 'confirmSetup'
  | 'recipes'
  | 'presets'
  | 'update'
  | 'relinkNotice'
  | 'relinkError'
  | 'paste'
  | 'queue'
  | 'quit'
  | null;
export interface AppState
  extends
    SetupState,
    NamedState,
    RelinkState,
    ExportState,
    PickerState,
    LibraryState,
    RollState,
    PaletteState,
    SheetState,
    RemapState,
    HelpState,
    SuggestState,
    SelectionState,
    UpdatesState,
    FailureState {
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

  /** The import wizard (store/import.ts). */
  imp: ImportState;

  overlay: Overlay;
  toastMsg: string | null;
}

export interface Actions
  extends
    ModeActions,
    ZoomActions,
    SetupActions,
    NamedActions,
    RecipeActions,
    PresetActions,
    RelinkActions,
    ExportActions,
    ImportActions,
    PickerActions,
    LibraryActions,
    RollActions,
    PaletteActions,
    SheetActions,
    RemapActions,
    HelpActions,
    SuggestActions,
    SelectionActions,
    UpdatesActions,
    FailureActions {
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

  /** Review and Edit's Ctrl ⇧ D: a copy of the variant on show, which is shown then. */
  duplicateOpen(): Promise<void>;

  /** Change a preference with its control (FR-DATA-06); the backend saves them. */
  setPreference(control: Control, op: Op): Promise<void>;
  /** Run the GPU self-test and report it (FR-VIEW-05); `announce` says how it went. */
  selfTest(announce?: boolean): Promise<void>;

  // overlays
  setOverlay(o: Overlay): void;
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

/** The open scan's frame states, in frame order. */
const openStates = (): FrameState[] => {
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

/** What Export acts on: the open variant in Review and Edit, else the roll's pick. */
function exportSubject(s: AppState): VariantRef | null {
  const d = data();
  if (onScan(s) && d.open) return { scan: d.open.scan.id, variant: d.open.variant.meta.id };
  return curRoll(s)?.pick ?? null;
}

// ---- module-level effects ------------------------------------------------------

let toastTimer: ReturnType<typeof setTimeout> | undefined;

/** Pages visited, for Esc ("back to the page you came from"). */
const navHistory: { screen: Screen; rollId: RollId | null; view: VariantRef | null }[] = [];
let popping = false;

const SURROUNDS: Surround[] = ['black', 'dark', 'mid'];
const REVIEW_MODES: ReviewMode[] = ['grid', 'strip', 'single'];
const clamp = (i: number, n: number) => Math.max(0, Math.min(n - 1, i));

const initialState = (): AppState => ({
  screen: 'library',
  from: 'library',
  rollId: null,
  view: null,
  active: 0,
  ...initialLibrary(),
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
  ...initialNamed(),
  relink: null,
  pasteChoice: null,
  pendingSetup: null,
  ...initialRoll(),
  ...initialPickers(),
  imp: initialImport(),
  overlay: null,
  ...initialExport(),
  ...initialPalette(),
  ...initialSheet(),
  ...initialRemap(),
  ...initialHelp(),
  ...initialSuggest(),
  ...initialSelection(),
  ...initialUpdates(),
  ...initialFailure(),
  toastMsg: null,
});

export const useApp = create<Store>()((set, get) => {
  /** The last Lab step sent, while a run of them can go on. */
  let lastStep: { frame: string; control: LabControl; at: number } | null = null;

  /**
   * Send a command. Resolves with its reply once the data has caught up, or
   * with null after telling the user why the backend refused it.
   */
  const send = async (command: Request, messages?: Messages): Promise<Reply | null> => {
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
      const switching = !!was && !sameVariant(was, ref) && !!data().rolls[id]?.scans.some((e) => e.id === was.scan);
      frame ??= switching ? get().active : undefined;
      const reply = await send(
        { type: 'openScan', scan: ref.scan, variant: ref.variant },
        { offline: OFFLINE.review, notLoaded: OFFLINE.review },
      );
      // A scan whose settings are damaged shows its roll page instead,
      // where it can start over (#224).
      if (!reply && data().unreadable[ref.scan]?.type === 'damaged' && get().screen !== 'roll') get().openRoll(id);
      const open = data().open;
      if (!reply || !open) return;
      const n = open.frameIds.length;
      set({
        screen: 'scan',
        rollId: id,
        view: { scan: ref.scan, variant: ref.variant },
        active: clamp(frame ?? open.variant.strip.activeFrame - 1, n),
        selection: null,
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
      if (scanPage && prev.view && prev.rollId && !sameVariant(prev.view, openRef())) {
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
      // Onto every selected frame (FR-ROLL-03).
      const frames = selectedFrames(get());
      if (!frame || !(await send({ type: 'paste', frames, groups: chosen }))) return;
      set({ overlay: null, pasteChoice: null });
      const [lo, hi] = selectedRange(get());
      get().toast(pastedText(lo + 1, chosen, hi + 1));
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
      // A move without Shift leaves one frame selected (FR-ROLL-03).
      if (get().selection) set({ selection: null });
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

    // ---- the named libraries: recipes and export presets -----------------------

    ...namedActions({ state: () => get(), set: (p) => set(p), send, toast: (msg) => get().toast(msg) }),
    ...recipeActions({
      state: () => get(),
      send,
      toast: (msg) => get().toast(msg),
      openNamed: (kind, select) => get().openNamed(kind, select),
      frame: () => {
        const id = activeFrame(get());
        return (id && data().frames[id]) || null;
      },
    }),
    ...presetActions({
      send,
      toast: (msg) => get().toast(msg),
      openNamed: (kind, select) => get().openNamed(kind, select),
      chosen: () => data().preferences?.exportPreset ?? null,
    }),

    ...relinkActions({
      state: () => get(),
      set: (p) => set(p),
      toast: (msg) => get().toast(msg),
      importInto(roll, path) {
        get().goImport('existing', roll);
        void get().readFolder(path);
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

    // ---- the library, the roll page and the pickers --------------------------

    ...libraryActions({ state: () => get(), set: (p) => set(p), send, toast: (msg) => get().toast(msg) }),

    ...rollActions({
      state: () => get(),
      set: (p) => set(p),
      send,
      toast: (msg) => get().toast(msg),
      roll: () => curRoll(get()),
      openVariant: (roll, ref) => get().openVariant(roll, ref),
    }),

    ...pickerActions({
      state: () => get(),
      set: (p) => set(p),
      send,
      toast: (msg) => get().toast(msg),
      roll: () => curRoll(get()),
      singleDay: (r) => isSingleDay(get(), r),
      setRoll: (id, patch) => get().setRoll(id, patch),
      impSet: (p) => get().impSet(p),
    }),

    // ---- import ----------------------------------------------------------------

    ...importActions({
      state: () => get(),
      set: (p) => set(p),
      send,
      toast: (msg) => get().toast(msg),
      goImport: () => get().goImport(),
      openVariant: (roll, ref, frame) => get().openVariant(roll, ref, frame),
      openRoll(roll, row) {
        get().openRoll(roll);
        set({ rowSel: row });
      },
    }),

    // ---- export ----------------------------------------------------------------

    ...exportActions({
      state: () => get(),
      set: (p) => set(p),
      send,
      toast: (msg) => get().toast(msg),
      subject() {
        const s = get();
        if (s.screen === 'library') {
          const lib = libList();
          const r = lib[Math.min(s.libSel, lib.length - 1)];
          if (!r) return null;
          set({ rollId: r.id });
        }
        return exportSubject(get());
      },
      onScan: () => onScan(get()),
      frame: () => activeFrame(get()),
      selected: () => selectedFrames(get()),
    }),

    ...paletteActions({ state: () => get(), set: (p) => set(p) }),
    ...sheetActions({ state: () => get(), set: (p) => set(p) }),
    ...remapActions({ state: () => get(), set: (p) => set(p), send, toast: (msg) => get().toast(msg) }),
    ...helpActions({
      state: () => get(),
      set: (p) => set(p),
      send: (c) => send(c),
      data: () => ({ rolls: Object.keys(data().rolls).length, preferences: data().preferences }),
    }),

    ...suggestActions({ state: () => get(), set: (p) => set(p) }),
    ...updatesActions({
      set: (p) => set(p),
      toast: (msg) => get().toast(msg),
      wanted: () => !!data().preferences?.checkUpdates,
      exporting: () => data().exports.some(isActive),
    }),
    ...selectionActions({
      state: () => get(),
      set: (p) => set(p),
      cursor: (i) => {
        set({ active: i });
        reportCursor();
      },
      send: (c) => send(c),
      toast: (msg) => get().toast(msg),
    }),

    ...failureActions({ set: (p) => set(p), toast: (msg) => get().toast(msg) }),

    // ---- the variant on show, and the preferences ----------------------------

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
        ...(overlay === 'recipes' || overlay === 'presets' ? {} : { named: null }),
      });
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
  stopExportToast();
  navHistory.length = 0;
  popping = false;
  useApp.setState(initialState());
}
