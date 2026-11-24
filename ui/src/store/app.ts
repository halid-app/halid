// UI state and actions. What's on screen, the cursor, the layout, overlays,
// pickers, the palette and the library query being typed are the UI's own.
// Everything about rolls, scans and frames is the backend's (SPEC §9.3):
// actions send it commands, and the data comes back through `useData`.
//
// One store, in slices: this file assembles them and keeps what they share
// (the cursor and the frame actions, Review and Edit's view and Edit's
// sidebar). Each slice's reactions to the stores are its own (`watchX`),
// started here.
import { create } from 'zustand';
import { backend, CommandFailure } from '../backend';
import * as latency from '../backend/latency';
import type { Action, Control, LabControl, Op, Pick as VariantRef, RollId } from '../backend/contract.gen';
import { isActive } from '../domain/exportJobs';
import { findScan } from '../domain/rolls';
import { selfTestToast } from '../domain/preview';
import { continues, type Run } from '../domain/runs';
import { nextOpen } from '../domain/states';
import { REVIEW_MODE_KEYS, SURROUND_KEYS, type DetailTab, type ReviewMode, type Surround } from '../domain/types';
import { selfTest } from '../gpu/selftest';
import { clampIndex, cycle } from '../lib/lists';
import { keyLabel } from '../keys/describe';
import { frameAt, libraryRolls, openStates, rollOnShow, useData } from './data';
import { errorText } from './messages';
import {
  exportActions,
  initialExport,
  stopExportToast,
  watchExport,
  type ExportActions,
  type ExportState,
} from './export';
import { clipboardActions, initialClipboard, type ClipboardActions, type ClipboardState } from './clipboard';
import { failureActions, initialFailure, type FailureActions, type FailureState } from './failure';
import { helpActions, initialHelp, type HelpActions, type HelpState } from './help';
import { importActions, initialImport, watchImport, type ImportActions, type ImportState } from './import';
import { initialLibrary, libraryActions, type LibraryActions, type LibraryState } from './library';
import { initialMode, modeActions, watchMode, type ModeActions, type ModeState } from './mode';
import { initialNav, navActions, resetNav, watchNav, type NavActions, type NavState } from './nav';
import { initialPalette, paletteActions, type PaletteActions, type PaletteState } from './palette';
import { clampWidth, loadSidebar, saveSidebar, type SidebarLayout } from './persist';
import { initialPickers, pickerActions, type PickerActions, type PickerState } from './pickers';
import { initialRelink, relinkActions, type RelinkActions, type RelinkState } from './relink';
import { initialRemap, remapActions, watchRemap, type RemapActions, type RemapState } from './remap';
import { initialNamed, namedActions, type NamedActions, type NamedState } from './named';
import {
  allClosed,
  closed,
  initialOverlays,
  opened,
  type OverlayActions,
  type OverlayHost,
  type OverlayId,
  type OverlayState,
} from './overlays';
import { presetActions, type PresetActions } from './presets';
import { recipeActions, type RecipeActions } from './recipes';
import { initialRoll, isSingleDay, rollActions, type RollActions, type RollState } from './roll';
import { initialSetups, setupActions, type SetupActions, type SetupState } from './setups';
import type { Send } from './slice';
import {
  initialSelection,
  selectedFrames,
  selectionActions,
  type SelectionActions,
  type SelectionState,
} from './selection';
import { initialSheet, sheetActions, type SheetActions, type SheetState } from './sheet';
import { initialSuggest, suggestActions, type SuggestActions, type SuggestState } from './suggest';
import { initialUpdates, updatesActions, type UpdatesActions, type UpdatesState } from './updates';
import { initialZoom, zoomActions, type ZoomActions, type ZoomState } from './zoom';

export interface AppState
  extends
    NavState,
    OverlayState,
    ModeState,
    ZoomState,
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
    FailureState,
    ClipboardState {
  /** The cursor: the active frame's position in the open scan, from 0. */
  active: number;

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

  /** The import wizard (store/import.ts). */
  imp: ImportState;

  toastMsg: string | null;
}

export interface Actions
  extends
    NavActions,
    OverlayActions,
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
    FailureActions,
    ClipboardActions {
  toast(msg: string): void;

  // frames (Review and Edit)
  /** A Lab step on the active frame; `held`: its key is held down. */
  step(k: LabControl, direction: 1 | -1, coarse: boolean, held?: boolean): void;
  accept(): void;
  toggleAccept(): void;
  acceptStrip(): Promise<void>;
  applyRemaining(): Promise<void>;
  copyPrev(): void;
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
  /** The active frame's placed corners teach its run of the roll, or stop (FR-GEO-11). */
  teachRoll(): Promise<void>;
  /** Flip the whole scan (FR-GEO-03): every frame but those flipped by hand. */
  flipScan(): Promise<void>;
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
}

export type Store = AppState & Actions;

// ---- selectors ---------------------------------------------------------------

const data = () => useData.getState();

/** The roll on show: the roll page's or the open scan's, else the library's first. */
export const curRoll = (s: Pick<AppState, 'rollId'>) => rollOnShow(data(), s.rollId);

export const activeFrame = (s: Pick<AppState, 'active'>) => frameAt(data(), s.active);

export const reviewCount = (s: Pick<AppState, 'reviewMode'>) => {
  const per = data().open?.framesPerStrip ?? 6;
  return s.reviewMode === 'single' ? 1 : per >= 6 ? 3 : 2;
};

export const surroundOf = (s: AppState) => (s.screen === 'detail' ? s.surroundEdit : s.surroundReview);

const onScan = (s: AppState) => s.screen === 'scan' || s.screen === 'detail';

/** What Export acts on: the open variant in Review and Edit, else the roll's pick. */
function exportSubject(s: AppState): VariantRef | null {
  const d = data();
  if (onScan(s) && d.open) return { scan: d.open.scan.id, variant: d.open.variant.meta.id };
  return curRoll(s)?.pick ?? null;
}

// ---- module-level effects ------------------------------------------------------

let toastTimer: ReturnType<typeof setTimeout> | undefined;

const initialState = (): AppState => ({
  ...initialNav(),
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
  ...initialMode(),
  ...initialZoom(),
  ...initialSetups(),
  ...initialNamed(),
  ...initialRelink(),
  ...initialClipboard(),
  ...initialRoll(),
  ...initialPickers(),
  imp: initialImport(),
  ...initialOverlays(),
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
  /** The last Lab step sent, while a run of them can go on: its frame and control, and the run's number. */
  let lastStep: (Run & { run: number }) | null = null;
  /** The runs' numbers for the backend (`RunId`): a new one for each run. */
  let runs = 0;
  const newRun = () => ++runs;
  /** The run of the drag going on, if any: its number. */
  let dragRun = 0;

  /**
   * Send a command. Resolves with its reply once the data has caught up, or
   * with null after telling the user why the backend refused it.
   */
  const send: Send = async (command, messages) => {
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

  /** Overlays opened and closed with the state they show, in one change (store/overlays.ts). */
  const overlays: OverlayHost<OverlayId, Partial<AppState>> = {
    open: (o, p, at) => set({ ...opened(get(), o, at), ...p }),
    close: (p) => set({ ...allClosed(get()), ...p }),
  };

  /** What every slice gets (store/slice.ts): the state, the backend, the toast and the overlays. */
  const host = { state: get, set, send, toast: (msg: string) => get().toast(msg), ...overlays };

  /** A roll's page, with `row` selected: where an import or a bring back ends. */
  const openRollAt = (roll: RollId, row: VariantRef) => {
    get().openRoll(roll);
    set({ rowSel: row });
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

    ...navActions({ ...host, reportCursor, offerNewerSetup: (scan, newer) => get().offerNewerSetup(scan, newer) }),

    // ---- frames --------------------------------------------------------------

    step(k, direction, coarse, held = false) {
      // A run: one control's steps on one frame, its key held or pressed
      // again quickly. The backend makes it one step to undo.
      const frame = activeFrame(get());
      const id = `${frame} ${k}`;
      const now = Date.now();
      const run = frame && lastStep && continues(lastStep, id, held, now) ? lastStep.run : newRun();
      void act({ type: 'step', control: k, direction: direction > 0 ? 'increase' : 'decrease', coarse, run });
      lastStep = frame ? { id, at: now, run } : null;
    },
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
      const active = clampIndex(i, n);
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
      set((s) => ({ reviewMode: cycle(REVIEW_MODE_KEYS, s.reviewMode, 1) }));
    },
    setSurround(which, v) {
      set(which === 'edit' ? { surroundEdit: v } : { surroundReview: v });
    },
    cycleSurround() {
      const s = get();
      s.setSurround(s.screen === 'detail' ? 'edit' : 'review', cycle(SURROUND_KEYS, surroundOf(s), 1));
    },
    setDetailTab(detailTab) {
      set({ detailTab });
    },
    setBefore(before) {
      if (get().before !== before) set({ before });
    },

    // ---- Edit's settings and sidebar -------------------------------------------

    async control(control, op, drag = false) {
      // A drag's first change begins its run, and the rest go on with it.
      if (!drag) dragRun = newRun();
      await act({ type: 'control', control, op, run: dragRun });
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
    async teachRoll() {
      const frame = activeFrame(get());
      if (!frame) return;
      const reply = await act({ type: 'teachRoll' });
      const f = data().frames[frame];
      if (reply?.type === 'changed' && reply.frames && f && !f.edit.geometry.teaches)
        get().toast(`Frame ${f.index} is no longer the frame reference`);
    },
    async flipScan() {
      const frame = activeFrame(get());
      const scan = data().open?.scan.id;
      if (!frame || !scan) return;
      const reply = await send({ type: 'flipScan', frame });
      if (reply?.type !== 'changed') return;
      // The library's setup the scan was made with takes the side too.
      const setup = findScan(data().rolls, scan)?.entry.summary?.setup;
      const kept = data().setups.find((s) => s.id === setup?.id);
      get().toast(
        kept
          ? `The whole scan is flipped, and new scans with ${kept.name} start that way`
          : 'The whole scan is flipped',
      );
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

    ...zoomActions(host),

    // ---- the scan-setup library -----------------------------------------------

    ...setupActions({
      ...host,
      changeImport: (patch) => get().changeImport(patch),
      scan(scan) {
        const entry = findScan(data().rolls, scan)?.entry;
        if (!entry) return null;
        return {
          folder: entry.path,
          frames: entry.summary?.frames.length ?? 0,
          variants: entry.summary?.variants.length ?? 1,
        };
      },
    }),

    // ---- the named libraries: recipes and export presets -----------------------

    ...namedActions(host),
    ...recipeActions({
      ...host,
      openNamed: (kind, select) => get().openNamed(kind, select),
      frame: () => {
        const id = activeFrame(get());
        return (id && data().frames[id]) || null;
      },
    }),
    ...presetActions({
      ...host,
      openNamed: (kind, select) => get().openNamed(kind, select),
      chosen: () => data().preferences?.exportPreset ?? null,
    }),

    ...relinkActions({
      ...host,
      importInto(roll, path) {
        get().goImport('existing', roll);
        void get().readFolder(path);
      },
    }),

    // ---- Edit's modes ----------------------------------------------------------

    ...modeActions({ ...host, frame: () => activeFrame(get()), act, newRun }),

    // ---- the library, the roll page and the pickers --------------------------

    ...libraryActions(host),

    ...rollActions({
      ...host,
      roll: () => curRoll(get()),
      openVariant: (roll, ref) => get().openVariant(roll, ref),
      openRoll: openRollAt,
    }),

    ...pickerActions({
      ...host,
      roll: () => curRoll(get()),
      singleDay: (r) => isSingleDay(get(), r),
      setRoll: (id, patch) => get().setRoll(id, patch),
      impSet: (p) => get().impSet(p),
    }),

    // ---- import ----------------------------------------------------------------

    ...importActions({
      ...host,
      goImport: () => get().goImport(),
      openVariant: (roll, ref, frame) => get().openVariant(roll, ref, frame),
      openRoll: openRollAt,
      newVariant: () => get().newVariant('auto'),
    }),

    // ---- export ----------------------------------------------------------------

    ...exportActions({
      ...host,
      subject() {
        const s = get();
        if (s.screen === 'library') {
          const lib = libraryRolls();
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

    ...paletteActions(host),
    ...sheetActions(host),
    ...remapActions(host),
    ...helpActions({
      ...host,
      data: () => ({ rolls: Object.keys(data().rolls).length, preferences: data().preferences }),
    }),

    ...suggestActions(host),
    ...updatesActions({
      ...host,
      wanted: () => !!data().preferences?.checkUpdates,
      exporting: () => data().exports.some(isActive),
    }),
    ...selectionActions({
      ...host,
      cursor: (i) => {
        set({ active: i });
        reportCursor();
      },
    }),

    ...failureActions(host),
    ...clipboardActions({ ...host, frame: () => activeFrame(get()) }),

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

    openOverlay(o) {
      overlays.open(o);
    },
    closeOverlay() {
      set(closed(get()));
    },
  };
});

watchNav(useApp);
watchRemap(useApp);
watchMode(useApp);
watchExport(useApp);
watchImport(useApp);

/** Forget the session's UI: back to the library (tests, and a new session). */
export function resetUi() {
  clearTimeout(toastTimer);
  stopExportToast();
  resetNav();
  useApp.setState(initialState());
}
