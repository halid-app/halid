// UI state and actions, in slices; rolls, scans and frames are the backend's (SPEC §9.3), read through `useData`.
import { create } from 'zustand';
import { backend, CommandFailure } from '../backend';
import * as latency from '../backend/latency';
import type {
  Action,
  Control,
  Decision,
  FrameId,
  LabControl,
  Only,
  Op,
  Pick as VariantRef,
  RollId,
} from '../backend/contract.gen';
import { KEYS_CHANGED } from '../controls/preferences';
import { isActive } from '../domain/exportJobs';
import { FILMSTRIP_MIN_WINDOW } from '../domain/filmstrip';
import { findScan, scansOf, variantOf } from '../domain/rolls';
import { selfTestSaid } from '../domain/preview';
import { REVIEW_PAGES } from '../domain/ranges';
import { continues, type Run } from '../domain/runs';
import { isDone, LOOK_FOR, nextOpen, nextWhere } from '../domain/states';
import { correctionsText } from '../domain/steps';
import { steppedText } from '../domain/undo';
import { REVIEW_MODE_KEYS, SURROUND_KEYS, type DetailTab, type ReviewMode, type Surround } from '../domain/types';
import { selfTest } from '../gpu/selftest';
import { clampIndex, cycle } from '../lib/lists';
import { keyLabel } from '../keys/describe';
import { frameAt, openStates, preferences, rollOnShow, useData, type OnShow } from './data';
import { errorText, undoable } from './messages';
import { hideFocusTip } from './tip';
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
import { elsewhereActions, watchElsewhere, type ElsewhereActions } from './elsewhere';
import { findActions, watchFind, type FindActions } from './find';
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
import {
  initialUpdates,
  stopWatchingForUpdates,
  updatesActions,
  type UpdatesActions,
  type UpdatesState,
} from './updates';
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

  imp: ImportState;

  /** The status line's message, until the next or a page change (SPEC §10). */
  status: string | null;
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
    FindActions,
    ElsewhereActions,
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
  /** A refusal, an error or a short confirmation, to the status line. */
  say(msg: string): void;

  /** A Lab step on the active frame; `held`: its key is held down. */
  step(k: LabControl, direction: 1 | -1, coarse: boolean, held?: boolean): void;
  accept(): void;
  toggleAccept(): void;
  /** Accept the frames on show (FR-LAB-14) and go on to the next ones. */
  acceptStrip(): Promise<void>;
  applyRemaining(): Promise<void>;
  copyPrev(): Promise<void>;
  /** Every correction off but the geometry: the steps, the levels back to auto, the fine-tune gone. */
  resetCorrections(): Promise<void>;
  skip(): void;
  reset(): Promise<void>;
  /** On the active frame; `decision`: only an accept or a skip, as Review undoes. */
  undo(only?: Only): Promise<void>;
  redo(only?: Only): Promise<void>;
  go(i: number): void;
  /** To the next frame still to decide, or marked CHECK CROP, round the end of the roll. */
  goNext(look: keyof typeof LOOK_FOR): void;
  strip(delta: number): void;

  setReviewMode(m: ReviewMode): void;
  cycleReviewMode(): void;
  setSurround(which: 'review' | 'edit', v: Surround): void;
  cycleSurround(): void;
  setDetailTab(t: DetailTab): void;
  setBefore(on: boolean): void;

  /** A setting changed with its control: a frame's or the variant's, from the active frame. */
  control(control: Control, op: Op, drag?: boolean): Promise<void>;
  resetColour(): void;
  /** Detect frame again: the active frame back on the corners detection found. */
  detectAgain(): Promise<void>;
  /** The active frame's placed corners teach its run of the roll, or stop (FR-GEO-11). */
  teachRoll(): Promise<void>;
  /** Flip the whole scan (FR-GEO-03): every frame but those flipped by hand. */
  flipScan(): Promise<void>;
  /** Turn the whole scan 180° (FR-GEO-12): every frame, its own turns on top. */
  turnScan(): Promise<void>;
  /** The crop back to the detected frame's largest. */
  resetCrop(): void;
  /** Fine-tune on, or off: off puts the points back. */
  setFineTune(on: boolean): void;
  setClipping(on: boolean): void;
  setSidebarWidth(w: number): void;
  toggleSidebar(): void;
  /** Edit's filmstrip shown or hidden, remembered as a preference (FR-LAB-01). */
  toggleFilmstrip(): Promise<void>;

  /** Review and Edit's Ctrl ⇧ D: a copy of the variant on show, which is shown then. */
  duplicateOpen(): Promise<void>;

  /** Change a preference with its control (FR-DATA-06); the backend saves them. */
  setPreference(control: Control, op: Op): Promise<void>;
  /** Run the GPU self-test and report it (FR-VIEW-05); `announce` says how it went. */
  selfTest(announce?: boolean): Promise<void>;
}

export type Store = AppState & Actions;

const data = () => useData.getState();

export const curRoll = (s: OnShow) => rollOnShow(data(), s);

export const activeFrame = (s: Pick<AppState, 'active'>) => frameAt(data(), s.active);

/** How many frames Review's layout shows: a strip in Overview, a page in Strip and Single. */
export const pageSize = (s: Pick<AppState, 'reviewMode'>) =>
  REVIEW_PAGES[s.reviewMode].size(data().open?.framesPerStrip ?? 6);

/** The frames on show in Review, from the first's place: what accept strip takes. */
const onShow = (s: Pick<AppState, 'reviewMode' | 'active'>): [first: number, size: number] => {
  const size = pageSize(s);
  return [Math.floor(s.active / size) * size, size];
};

export const surroundOf = (s: AppState) => (s.screen === 'detail' ? s.surroundEdit : s.surroundReview);

const onScan = (s: AppState) => s.screen === 'scan' || s.screen === 'detail';

/** The variant on show: open in Review and Edit, or selected on the roll page. */
export function variantOnShow(s: AppState, open = data().open): VariantRef | null {
  if (onScan(s) && open) return { scan: open.scan.id, variant: open.variant.meta.id };
  return s.screen === 'roll' ? s.rowSel : null;
}

/** What Export acts on: the variant on show; in the library, the roll's pick (FR-VER-03). */
const exportSubject = (s: AppState): VariantRef | null => variantOnShow(s) ?? curRoll(s)?.pick ?? null;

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
  status: null,
});

export const useApp = create<Store>()((set, get) => {
  /** The last Lab step sent, while a run of them can go on: its frame and control, and the run's number. */
  let lastStep: (Run & { run: number }) | null = null;
  let runs = 0;
  const newRun = () => ++runs;
  let dragRun = 0;

  const send: Send = async (command, messages) => {
    // Anything but a Lab step ends a run of them.
    if (command.type !== 'applyAction' || command.action.type !== 'step') lastStep = null;
    try {
      return await backend().call(command);
    } catch (e) {
      if (!(e instanceof CommandFailure)) throw e;
      const text = errorText(e.error, messages);
      if (text) get().say(text);
      return null;
    }
  };

  /** Overlays opened and closed with the state they show, in one change (store/overlays.ts). */
  const overlays: OverlayHost<OverlayId, Partial<AppState>> = {
    open: (o, p, at) => set({ ...opened(get(), o, at), ...p }),
    close: (p) => set({ ...allClosed(get()), ...p }),
  };

  const host = { state: get, set, send, say: (msg: string) => get().say(msg), ...overlays };

  /** A roll's page, with `row` selected: where an import or a bring back ends. */
  const openRollAt = (roll: RollId, row: VariantRef) => {
    get().openRoll(roll);
    set({ rowSel: row });
  };

  /** `movesTo`: the frame the cursor goes on to with it, where an undo takes it back (FR-LAB-11). */
  const act = (action: Action, movesTo?: FrameId) => {
    const frame = activeFrame(get());
    if (!frame) return Promise.resolve(null);
    latency.changed(frame);
    return send({ type: 'applyAction', frame, action, movesTo });
  };

  /** Several frames take it together, as one change (§5.3). */
  const decide = (frames: FrameId[], decision: Decision, movesTo?: FrameId) => {
    const frame = activeFrame(get());
    if (frame) latency.changed(frame);
    return send({ type: 'decide', frames, decision, movesTo });
  };

  /** With several frames selected they all take it, and nothing moves (FR-ROLL-03). */
  const decideSelected = (decision: Decision) => {
    const frames = selectedFrames(get());
    if (frames.length < 2) return false;
    void decide(frames, decision);
    return true;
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

  /** In Edit the next frame comes up at once, so a key pressed straight after acts on it; refused, the frame comes back. */
  const decided = async (action: Action, moves: boolean) => {
    const before = get();
    const ids = data().open?.frameIds ?? [];
    const next = moves && before.screen === 'detail' ? clampIndex(before.active + 1, ids.length) : before.active;
    const reply = act(action, next === before.active ? undefined : ids[next]); // for this frame, taken now
    if (next === before.active) return void (await reply);
    before.go(next);
    if (!(await reply) && get().active === next) get().go(before.active);
  };

  /** Edit has no export button in view, as Review has: a decision that leaves no frame to decide says so. */
  const sayIfDone = async (decision: () => Promise<void>) => {
    const was = isDone(openStates());
    await decision();
    if (!was && get().screen === 'detail' && isDone(openStates()))
      get().say(`Every frame decided · ${keyLabel('export.open')} exports`);
  };

  /** The cursor goes to the frame it stepped from: a decision's, when it was taken back from the next. */
  const undoOrRedo = async (undo: boolean, only?: Only): Promise<void> => {
    const frame = activeFrame(get());
    const reply = frame && (await send({ type: undo ? 'undo' : 'redo', frame, only }));
    if (!frame || !reply) return;
    const verb = undo ? 'undo' : 'redo';
    if (reply.type !== 'stepped') {
      const view = data().frames[frame];
      const edits = only === 'decision' && (undo ? view?.canUndo : view?.canRedo);
      return get().say(
        edits
          ? `Review undoes only accepts and skips — press ${keyLabel('view.toggleEdit', ['scan'])} to ${verb} in Edit`
          : `Nothing to ${verb} on frame ${get().active + 1}`,
      );
    }
    const at = data().open?.frameIds.indexOf(reply.frame) ?? -1;
    if (at >= 0 && at !== get().active) get().go(at);
    get().say(steppedText(undo, reply.frames, reply.change, data().open?.variant.meta.filmType ?? 'c41'));
  };

  return {
    ...initialState(),

    say(msg) {
      set({ status: msg });
      // The newest word wins the status line, over a focused control's tip.
      hideFocusTip();
    },

    ...navActions({ ...host, reportCursor, offerNewerSetup: (scan, newer) => get().offerNewerSetup(scan, newer) }),

    step(k, direction, coarse, held = false) {
      // A run: one control's steps on one frame, its key held or pressed again quickly; one step to undo.
      const frame = activeFrame(get());
      const id = `${frame} ${k}`;
      const now = Date.now();
      const run = frame && lastStep && continues(lastStep, id, held, now) ? lastStep.run : newRun();
      void act({ type: 'step', control: k, direction: direction > 0 ? 'increase' : 'decrease', coarse, run });
      lastStep = frame ? { id, at: now, run } : null;
    },
    accept() {
      if (!decideSelected('accept')) void sayIfDone(() => decided({ type: 'accept' }, true));
    },
    toggleAccept() {
      if (!decideSelected('toggleAccept')) void sayIfDone(async () => void (await act({ type: 'toggleAccept' })));
    },
    async acceptStrip() {
      const [first, size] = onShow(get());
      const ids = data().open?.frameIds ?? [];
      const frames = ids.slice(first, first + size);
      if (!frames.length) return;
      const states = openStates();
      const next = first + size < states.length ? nextOpen(states, first + size) : -1;
      // Moving on with it, so an undo on the frame it lands on takes it back (FR-LAB-11).
      const to = next >= 0 && next < ids.length ? ids[next] : undefined;
      const reply = await decide(frames, 'accept', to);
      if (reply?.type !== 'changed') return;
      if (to) get().go(next);
      const which = frames.length > 1 ? `frames ${first + 1}–${first + frames.length}` : `frame ${first + 1}`;
      const undo = keyLabel(get().screen === 'detail' ? 'frame.undo' : 'review.undo');
      get().say(
        reply.frames === frames.length
          ? `Accepted ${which} · ${undo} undoes`
          : reply.frames
            ? `Accepted ${reply.frames} of ${which}: the rest were accepted or skipped already · ${undo} undoes`
            : `Nothing to accept on ${which}: each is accepted or skipped already`,
      );
    },
    async applyRemaining() {
      const a = get().active;
      const reply = await act({ type: 'applyToRemaining' });
      if (reply?.type !== 'changed') return;
      get().say(
        reply.frames
          ? undoable(`Applied frame ${a + 1}'s steps to ${reply.frames} frames`)
          : `No other frame to apply frame ${a + 1}'s steps to: the rest are accepted, skipped or the same`,
      );
    },
    async copyPrev() {
      const [a, id] = [get().active, activeFrame(get())];
      const reply = await act({ type: 'copyPrevious' });
      if (reply?.type !== 'changed' || !id) return;
      const f = data().frames[id];
      const film = data().open?.variant.meta.filmType ?? 'c41';
      get().say(
        reply.frames
          ? undoable(`Frame ${a + 1} has frame ${a}'s steps now: ${(f && correctionsText(film, f.steps)) || 'auto'}`)
          : a
            ? `Frame ${a + 1} has frame ${a}'s steps already`
            : 'Frame 1 has no frame before it',
      );
    },
    async resetCorrections() {
      const a = get().active;
      const reply = await act({ type: 'resetCorrections' });
      if (reply?.type !== 'changed') return;
      get().say(
        reply.frames ? undoable(`Frame ${a + 1}'s steps and levels back to auto`) : `Frame ${a + 1} is at auto already`,
      );
    },
    skip() {
      if (decideSelected('toggleSkip')) return;
      // Unskipping stays: the frame is open to work on.
      const id = activeFrame(get());
      void sayIfDone(() => decided({ type: 'toggleSkip' }, !!id && data().frames[id]?.edit.state !== 'skipped'));
    },
    async reset() {
      const a = get().active;
      const reply = await act({ type: 'reset' });
      if (reply?.type !== 'changed') return;
      get().say(
        reply.frames ? undoable(`Frame ${a + 1}'s steps back to auto`) : `Frame ${a + 1}'s steps are at auto already`,
      );
    },
    undo: (only) => undoOrRedo(true, only),
    redo: (only) => undoOrRedo(false, only),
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
    goNext(look) {
      const { open, frames } = data();
      const ids = open?.frameIds ?? [];
      const edit = (i: number) => frames[ids[i]]?.edit;
      const at = nextWhere(ids.length, get().active, (i) => {
        const e = edit(i);
        return !!e && LOOK_FOR[look].is(e);
      });
      if (at < 0) get().say(LOOK_FOR[look].none);
      else get().go(at);
    },
    strip(delta) {
      const s = get();
      const n = data().open?.frameIds.length ?? 0;
      if (s.screen === 'scan' && s.reviewMode !== 'grid') {
        const [first, size] = onShow(s);
        s.go(first + delta * size);
        return;
      }
      const per = data().open?.framesPerStrip ?? 6;
      const st = Math.floor(s.active / per) + delta;
      if (st < 0 || st * per >= n) return;
      s.go(st * per + (s.active % per));
    },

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
        get().say(reply.frames ? `Frame ${index} detected again` : `Frame ${index} is on its detected corners`);
    },
    async teachRoll() {
      const frame = activeFrame(get());
      if (!frame) return;
      const reply = await act({ type: 'teachRoll' });
      const f = data().frames[frame];
      if (reply?.type === 'changed' && reply.frames && f && !f.edit.geometry.teaches)
        get().say(`Frame ${f.index} is no longer the frame reference`);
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
      get().say(
        kept
          ? `The whole scan is flipped, and new scans with ${kept.name} start that way`
          : 'The whole scan is flipped',
      );
    },
    async turnScan() {
      const frame = activeFrame(get());
      if (!frame) return;
      const reply = await send({ type: 'turnScan', frame });
      if (reply?.type === 'changed') get().say('The whole scan is turned 180°');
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
    async toggleFilmstrip() {
      if (window.innerHeight < FILMSTRIP_MIN_WINDOW)
        return get().say('No room for the filmstrip in a window this short');
      await get().setPreference('editFilmstrip', { type: 'cycle', direction: 'increase' });
      get().say(
        preferences().editFilmstrip
          ? 'Filmstrip shown'
          : `Filmstrip hidden · ${keyLabel('edit.toggleFilmstrip')} shows it`,
      );
    },
    toggleSidebar() {
      const hidden = !get().sidebar.hidden;
      layout({ ...get().sidebar, hidden });
      get().say(
        hidden ? `Sidebar hidden — Lab keys still work · ${keyLabel('edit.toggleSidebar')} shows it` : 'Sidebar shown',
      );
    },

    ...zoomActions(host),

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

    ...namedActions(host),
    ...recipeActions({
      ...host,
      openNamed: (kind, select) => get().openNamed(kind, select),
      frame: () => {
        const id = activeFrame(get());
        return (id && data().frames[id]) || null;
      },
      onShow: () => {
        const s = get();
        const ref = variantOnShow(s);
        const roll = curRoll(s);
        if (!ref || !roll) return null;
        const { scan, variant } = variantOf(scansOf(roll, data().setups, data().flats), ref);
        return scan && variant ? { ref, name: `${scan.name} · ${variant.name}` } : null;
      },
    }),
    ...presetActions({
      ...host,
      openNamed: (kind, select) => get().openNamed(kind, select),
      chosen: () => data().preferences?.exportPreset ?? null,
      selected: () => {
        const n = get().named;
        return n?.kind === 'presets' ? (data().exportPresets[n.selected]?.name ?? null) : null;
      },
    }),

    ...relinkActions({
      ...host,
      importInto(roll, path) {
        get().newImport('existing', roll);
        void get().readFolder(path);
      },
    }),

    ...findActions(host),
    ...elsewhereActions(host),

    ...modeActions({ ...host, frame: () => activeFrame(get()), act, newRun }),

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

    ...importActions({
      ...host,
      newImport: () => get().newImport(),
      openVariant: (roll, ref, frame) => get().openVariant(roll, ref, frame),
      openRoll: openRollAt,
      newVariant: () => get().newVariant('auto'),
    }),

    ...exportActions({
      ...host,
      subject: () => exportSubject(get()),
      onScan: () => onScan(get()),
      frame: () => activeFrame(get()),
      selected: () => selectedFrames(get()),
      openVariant: (roll, ref) => get().openVariant(roll, ref),
    }),

    ...paletteActions(host),
    ...sheetActions(host),
    ...remapActions({ ...host, back: () => set(closed(get())) }),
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
      s.say(`Duplicated “${source}” as “${data().open?.variant.meta.name}” — now working on the copy`);
    },
    async selfTest(announce = false) {
      const patches = await send({ type: 'gpuFixtures' });
      if (patches?.type !== 'gpuFixtures') return;
      await send({ type: 'reportGpu', report: selfTest(patches) });
      if (announce) get().say(selfTestSaid(useData.getState().preview));
    },
    async setPreference(control, op) {
      const before = useData.getState().preferenceValues[control];
      await send({ type: 'setPreference', control, op });
      const values = useData.getState().preferenceValues;
      const text = KEYS_CHANGED[control];
      if (text && values[control] !== before) get().say(text(values));
    },

    openOverlay(o) {
      overlays.open(o);
    },
    closeOverlay() {
      set(closed(get()));
    },
  };
});

watchNav(useApp);
watchFind(useApp);
watchElsewhere(useApp);
// A message is about the page it was said on, the failure page too: messages said on arriving come after the page change.
useApp.subscribe((s, prev) => {
  if ((s.screen !== prev.screen || s.rollId !== prev.rollId || s.failure !== prev.failure) && s.status === prev.status)
    useApp.setState({ status: null });
});
watchRemap(useApp);
watchMode(useApp);
watchExport(useApp);
watchImport(useApp);

/** Forget the session's UI: back to the library (tests, and a new session). */
export function resetUi() {
  stopExportToast();
  stopWatchingForUpdates();
  resetNav();
  useApp.setState(initialState());
}
