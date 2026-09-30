// App state and actions. The behaviour follows the v3 Claude Design
// prototype exactly, except that frames live per variant (SPEC §6.12): the
// prototype kept one frame list per roll.
import { create } from 'zustand';
import { formatDay, isoDay, parseDay, addDays, addMonths } from '../domain/dates';
import { exportCount } from '../domain/exportSummary';
import { fmt } from '../domain/formats';
import * as F from '../domain/frames';
import { isInactive, openState, ZERO_STEPS } from '../domain/steps';
import { shortStock, type Stock } from '../domain/stocks';
import { libraryList, pickFrames, variantAt } from '../domain/rolls';
import type {
  DetailTab,
  Filters,
  Frame,
  LibView,
  ReviewMode,
  Roll,
  Screen,
  SortKey,
  StepKey,
  Surround,
  VariantRef,
} from '../domain/types';
import { initialImport, makeFrames, MOCK_FOLDER, seedRolls, type ImportState } from '../mock/seed';
import { blurActive, focusById, IDS } from './dom';

export type Overlay = 'keys' | 'export' | 'remove' | 'delVar' | null;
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
}

interface UndoEntry {
  rollId: string;
  roll: Roll;
}

export interface AppState {
  screen: Screen;
  /** Where Import was opened from, for its back button. */
  from: Screen;
  rolls: Roll[];
  rollId: string;
  /** The scan and variant open in Review and Edit. */
  view: VariantRef;
  active: number;

  libView: LibView;
  libSel: number;
  sleeveOpen: string | null;
  sort: SortKey;
  search: string;
  filters: Filters;

  reviewMode: ReviewMode;
  surroundReview: Surround;
  surroundEdit: Surround;
  detailTab: DetailTab;
  before: boolean;
  /** Values of the Edit tabs' controls, by control id. */
  ctl: Record<string, string | number>;

  rowSel: VariantRef;
  formFocus: boolean;
  stock: StockPickerState;
  dp: DatePickerState | null;
  imp: ImportState;

  overlay: Overlay;
  palette: { open: boolean; q: string; hi: number };
  toastMsg: string | null;
  undoStack: UndoEntry[];
}

export interface Actions {
  toast(msg: string): void;

  // navigation
  openScan(id: string, frame?: number): void;
  openVariant(id: string, ref: VariantRef, frame?: number): void;
  openRoll(id: string): void;
  back(): void;
  goPrev(): boolean;
  goLibrary(): void;
  goImport(mode?: ImportState['mode'], target?: string): void;
  setScreen(screen: 'scan' | 'detail'): void;
  toggleEdit(): void;

  // frames (Review and Edit)
  step(k: StepKey, amount: number): void;
  accept(): void;
  toggleAccept(): void;
  acceptStrip(): void;
  applyRemaining(): void;
  copyPrev(): void;
  skip(): void;
  reset(): void;
  undo(): void;
  go(i: number): void;
  strip(delta: number): void;

  // review and edit view
  setReviewMode(m: ReviewMode): void;
  cycleReviewMode(): void;
  setSurround(which: 'review' | 'edit', v: Surround): void;
  cycleSurround(): void;
  setDetailTab(t: DetailTab): void;
  setBefore(on: boolean): void;
  setCtl(id: string, v: string | number): void;

  // library
  setLibView(v: LibView): void;
  setLibSel(i: number): void;
  setSort(s: SortKey): void;
  setSearch(q: string): void;
  setFilter<K extends keyof Filters>(k: K, v: Filters[K] | undefined): void;
  clearFilters(): void;
  openSleeve(id: string, i?: number): void;
  closeSleeve(): void;
  locate(id: string): void;

  // roll page
  setRoll(id: string, patch: Partial<Roll>): void;
  setFormat(format: Roll['format']): void;
  setRowSel(ref: VariantRef): void;
  moveRow(delta: number): void;
  setPick(): void;
  newVariant(): void;
  askDelVar(): void;
  delVar(): void;
  openSelVariant(): void;
  removeCur(): void;
  setFormFocus(on: boolean): void;

  // stock picker
  stockFocus(target: StockPickerState['target']): void;
  stockQuery(q: string): void;
  stockMove(delta: number, count: number): void;
  stockClose(): void;
  stockPick(st: Stock): void;
  stockCustom(): void;

  // date picker
  dpOpen(t: DateTarget, field: DateField): void;
  dpClose(): void;
  dpMove(days: number, months: number): void;
  dpPick(d: Date): void;
  dpSet(t: DateTarget, field: DateField, value: string): void;

  // import
  impSet(p: Partial<ImportState>): void;
  impNext(): void;
  impPrev(): void;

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

// ---- selectors -------------------------------------------------------------

export const curRoll = (s: AppState): Roll => s.rolls.find((r) => r.id === s.rollId) ?? s.rolls[0];

/** The variant open in Review/Edit; the roll's pick elsewhere. */
export const openRef = (s: AppState): VariantRef =>
  s.screen === 'scan' || s.screen === 'detail' ? s.view : curRoll(s).pick;

export const curVariant = (s: AppState) => variantAt(curRoll(s), openRef(s));
export const curFrames = (s: AppState): Frame[] => curVariant(s).variant.frames;

export const libList = (s: AppState): Roll[] =>
  libraryList(s.rolls, { search: s.search, filters: s.filters, sort: s.sort });

export const reviewCount = (s: AppState) => {
  const per = fmt(curRoll(s)).per;
  return s.reviewMode === 'single' ? 1 : per >= 6 ? 3 : 2;
};

export const surroundOf = (s: AppState) => (s.screen === 'detail' ? s.surroundEdit : s.surroundReview);

// ---- module-level effects ----------------------------------------------------

let toastTimer: ReturnType<typeof setTimeout> | undefined;
let importTimer: ReturnType<typeof setInterval> | undefined;
const stopImport = () => clearInterval(importTimer);

/** Pages visited, for Esc ("back to the page you came from"). */
const navHistory: { screen: Screen; rollId: string }[] = [];
let popping = false;

const SURROUNDS: Surround[] = ['black', 'dark', 'mid'];
const REVIEW_MODES: ReviewMode[] = ['grid', 'strip', 'single'];
const today = () => {
  const d = new Date();
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
};

export const initialState = (): AppState => ({
  screen: 'library',
  from: 'library',
  rolls: seedRolls(),
  rollId: 'cs',
  view: { s: 0, v: 0 },
  active: 15,
  libView: 'strips',
  libSel: 0,
  sleeveOpen: null,
  sort: 'shot',
  search: '',
  filters: {},
  reviewMode: 'grid',
  surroundReview: 'black',
  surroundEdit: 'black',
  detailTab: 'Lab',
  before: false,
  ctl: {},
  rowSel: { s: 0, v: 0 },
  formFocus: false,
  stock: { open: false, q: '', hi: 0, target: 'roll' },
  dp: null,
  imp: initialImport(),
  overlay: null,
  palette: { open: false, q: '', hi: 0 },
  toastMsg: null,
  undoStack: [],
});

export const useApp = create<Store>()((set, get) => {
  const updateRoll = (id: string, fn: (r: Roll) => Roll) =>
    set((s) => ({ rolls: s.rolls.map((r) => (r.id === id ? fn(r) : r)) }));

  const withUndo = (s: AppState, roll: Roll) => [...s.undoStack.slice(-99), { rollId: roll.id, roll }];

  /** Replace the open variant's frames, keeping the previous roll for Ctrl Z. */
  const editFrames = (fn: (frames: Frame[], r: Roll) => Frame[]) =>
    set((s) => {
      const r = curRoll(s);
      const ref = s.view;
      const { variant } = variantAt(r, ref);
      const frames = fn(variant.frames, r);
      if (frames === variant.frames) return {};
      const next: Roll = {
        ...r,
        scans: r.scans.map((sc, si) =>
          si !== ref.s ? sc : { ...sc, variants: sc.variants.map((v, vi) => (vi !== ref.v ? v : { ...v, frames })) },
        ),
      };
      return { rolls: s.rolls.map((x) => (x.id === r.id ? next : x)), undoStack: withUndo(s, r) };
    });

  const canEdit = () => {
    if (curRoll(get()).offline) {
      get().toast('Roll is offline — locate the drive to edit');
      return false;
    }
    return true;
  };

  const dateValues = (t: DateTarget) => {
    const s = get();
    if (t === 'roll') {
      const r = curRoll(s);
      return { from: r.from, to: r.single ? '' : r.to, single: !!r.single };
    }
    return { from: s.imp.from, to: s.imp.to, single: false };
  };

  const finishImport = () => {
    const { imp, rolls } = get();
    if (imp.mode === 'new') {
      const bw = imp.process === 'B&W';
      const shot = parseDay(imp.from);
      const month = shot ? formatDay(shot).split(' ').slice(1).join(' ') : 'Sep 2026';
      let name = `${shortStock(imp.stock)} · ${month}`;
      let seq: number | undefined;
      const sameDay = rolls.filter((x) => x.from && x.from === imp.from).length;
      if (sameDay) {
        name = `${name.split(' · ')[0]} · ${imp.from} · ${sameDay + 1}`;
        seq = sameDay + 1;
      }
      const roll: Roll = {
        id: 'ek',
        name,
        seq,
        stock: imp.stock,
        process: imp.process,
        iso: imp.iso,
        format: imp.format,
        bw,
        from: imp.from,
        to: imp.to,
        shotSort: shot ? isoDay(shot) : MOCK_FOLDER.shotSort,
        camera: imp.camera,
        lens: imp.lens,
        notes: '',
        offline: false,
        path: MOCK_FOLDER.path,
        levels: 'Roll',
        pick: { s: 0, v: 0 },
        scans: [
          {
            name: 'Scan 1',
            date: MOCK_FOLDER.scanDate,
            dateSort: MOCK_FOLDER.scanDateSort,
            setup: imp.setup,
            flat: imp.flat !== 'none',
            variants: [{ name: 'neutral', frames: makeFrames('ek', imp.format === '35mm' ? 36 : 12, bw) }],
          },
        ],
      };
      set((s) => ({ rolls: [roll, ...s.rolls.filter((r) => r.id !== 'ek')] }));
      get().openScan('ek', 0);
    } else {
      const t = rolls.find((r) => r.id === imp.target);
      if (!t) return;
      const n = pickFrames(t).length;
      updateRoll(t.id, (r) => ({
        ...r,
        scans: [
          {
            name: `Scan ${r.scans.length + 1}`,
            date: MOCK_FOLDER.scanDate,
            dateSort: MOCK_FOLDER.scanDateSort,
            setup: imp.setup,
            flat: imp.flat !== 'none',
            variants: [{ name: 'neutral', frames: makeFrames(`${r.id}-scan${r.scans.length + 1}`, n, r.bw) }],
          },
          ...r.scans,
        ],
        pick: { s: r.pick.s + 1, v: r.pick.v },
      }));
      get().openRoll(t.id);
      set({ rowSel: { s: 0, v: 0 } });
      get().toast('New scan added');
    }
  };

  return {
    ...initialState(),

    toast(msg) {
      clearTimeout(toastTimer);
      set({ toastMsg: msg });
      toastTimer = setTimeout(() => set({ toastMsg: null }), 2400);
    },

    // ---- navigation --------------------------------------------------------

    openScan(id, frame) {
      const r = get().rolls.find((x) => x.id === id);
      if (r) get().openVariant(id, r.pick, frame);
    },
    openVariant(id, ref, frame) {
      const r = get().rolls.find((x) => x.id === id);
      if (!r) return;
      const frames = variantAt(r, ref).variant.frames;
      const first = frames.findIndex((f) => f.state !== 'ACCEPTED' && f.state !== 'SKIPPED');
      set({
        screen: 'scan',
        rollId: id,
        view: { ...ref },
        active: frame ?? Math.max(0, first),
        overlay: null,
        sleeveOpen: null,
        before: false,
      });
    },
    openRoll(id) {
      const r = get().rolls.find((x) => x.id === id);
      if (!r) return;
      set({ screen: 'roll', rollId: id, rowSel: { ...r.pick }, overlay: null, sleeveOpen: null });
    },
    back() {
      const s = get();
      if (s.screen === 'detail') set({ screen: 'scan' });
      else if (s.screen === 'scan') s.openRoll(s.rollId);
      else if (s.screen === 'import') {
        stopImport();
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
      if (s.screen === 'import') stopImport();
      popping = true;
      set({ screen: prev.screen, rollId: prev.rollId, overlay: null, sleeveOpen: null });
      return true;
    },
    goLibrary() {
      stopImport();
      set({ screen: 'library', overlay: null, sleeveOpen: null });
    },
    goImport(mode, target) {
      stopImport();
      set((s) => ({
        screen: 'import',
        from: s.screen,
        overlay: null,
        sleeveOpen: null,
        imp: initialImport(mode, target),
      }));
    },
    setScreen(screen) {
      set({ screen });
    },
    toggleEdit() {
      set((s) => ({ screen: s.screen === 'detail' ? 'scan' : 'detail' }));
    },

    // ---- frames --------------------------------------------------------------

    step(k, amount) {
      if (!canEdit()) return;
      if (isInactive(curRoll(get()), k)) {
        get().toast(`${k.toUpperCase()} is inactive on B&W rolls`);
        return;
      }
      const a = get().active;
      editFrames((fr) => F.applyStep(fr, a, k, amount));
    },
    accept() {
      if (!canEdit()) return;
      const a = get().active;
      editFrames((fr) => F.accept(fr, a));
      const frames = curFrames(get());
      const n = F.nextOpen(frames, a + 1);
      if (n < frames.length) set({ active: n });
      else get().toast('Last frame — roll done');
    },
    toggleAccept() {
      if (!canEdit()) return;
      const a = get().active;
      editFrames((fr) => F.toggleAccept(fr, a));
    },
    acceptStrip() {
      if (!canEdit()) return;
      const s = get();
      const per = fmt(curRoll(s)).per;
      let start = 0;
      editFrames((fr) => {
        const res = F.acceptStrip(fr, s.active, per);
        start = res.start;
        return res.frames;
      });
      const frames = curFrames(get());
      if (start + per < frames.length) set({ active: F.nextOpen(frames, start + per) });
      get().toast('Strip accepted');
    },
    applyRemaining() {
      if (!canEdit()) return;
      const a = get().active;
      let count = 0;
      editFrames((fr) => {
        const res = F.applyToRemaining(fr, a);
        count = res.count;
        return res.count ? res.frames : fr;
      });
      get().toast(`Applied frame ${a + 1}'s steps to ${count} frames`);
    },
    copyPrev() {
      if (!canEdit()) return;
      const a = get().active;
      editFrames((fr) => F.copyPrevious(fr, a));
    },
    skip() {
      if (!canEdit()) return;
      const a = get().active;
      let skipped = false;
      editFrames((fr) => {
        const res = F.toggleSkip(fr, a);
        skipped = res.skipped;
        return res.frames;
      });
      if (skipped && a < curFrames(get()).length - 1) set({ active: a + 1 });
    },
    reset() {
      if (!canEdit()) return;
      const a = get().active;
      editFrames((fr) => F.resetFrame(fr, a));
    },
    undo() {
      const stack = get().undoStack;
      const last = stack[stack.length - 1];
      if (!last) return;
      set((s) => ({
        undoStack: s.undoStack.slice(0, -1),
        rolls: s.rolls.map((r) => (r.id === last.rollId ? last.roll : r)),
      }));
      get().toast('Undo');
    },
    go(i) {
      const n = curFrames(get()).length;
      set({ active: Math.max(0, Math.min(n - 1, i)) });
    },
    strip(delta) {
      const s = get();
      if (s.screen === 'scan' && s.reviewMode !== 'grid') {
        const c = reviewCount(s);
        s.go(Math.floor(s.active / c) * c + delta * c);
        return;
      }
      const per = fmt(curRoll(s)).per;
      const st = Math.floor(s.active / per) + delta;
      if (st < 0 || st * per >= curFrames(s).length) return;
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
    setCtl(id, v) {
      set((s) => ({ ctl: { ...s.ctl, [id]: v } }));
    },

    // ---- library -------------------------------------------------------------

    setLibView(libView) {
      set({ libView });
    },
    setLibSel(libSel) {
      set({ libSel });
    },
    setSort(sort) {
      set({ sort });
    },
    setSearch(search) {
      set({ search, libSel: 0 });
    },
    setFilter(k, v) {
      set((s) => ({ filters: { ...s.filters, [k]: v || undefined }, libSel: 0 }));
    },
    clearFilters() {
      set({ filters: {}, search: '' });
    },
    openSleeve(id, i) {
      set((s) => ({ sleeveOpen: id, libSel: i ?? s.libSel }));
    },
    closeSleeve() {
      set({ sleeveOpen: null });
    },
    locate(id) {
      get().setRoll(id, { offline: false });
      get().toast('Found ARCHIVE-02 — roll is online');
    },

    // ---- roll page -----------------------------------------------------------

    setRoll(id, patch) {
      updateRoll(id, (r) => ({ ...r, ...patch }));
    },
    setFormat(format) {
      const r = curRoll(get());
      if (format !== r.format) get().toast('Format changes the strip length — frames are re-cut');
      get().setRoll(r.id, { format });
    },
    setRowSel(rowSel) {
      set({ rowSel });
    },
    moveRow(delta) {
      const s = get();
      const rows = curRoll(s).scans.flatMap((sc, si) => sc.variants.map((_, vi) => ({ s: si, v: vi })));
      const i = rows.findIndex((x) => x.s === s.rowSel.s && x.v === s.rowSel.v);
      const next = rows[Math.max(0, Math.min(rows.length - 1, i + delta))];
      if (next) set({ rowSel: next });
    },
    setPick() {
      const s = get();
      const r = curRoll(s);
      const sel = s.rowSel;
      if (sel.s === r.pick.s && sel.v === r.pick.v) return;
      s.setRoll(r.id, { pick: { ...sel } });
      const { scan, variant } = variantAt(r, sel);
      s.toast(`${scan.name} · ${variant.name} is now the pick`);
    },
    newVariant() {
      const s = get();
      const r = curRoll(s);
      const si = s.rowSel.s;
      const scan = r.scans[si];
      if (!scan) return;
      const name = `variant ${scan.variants.length + 1}`;
      // A new variant starts from auto on the same RAW files.
      const frames = scan.variants[0].frames.map((f) => ({
        ...f,
        steps: { ...ZERO_STEPS },
        state: openState(ZERO_STEPS),
      }));
      updateRoll(r.id, (x) => ({
        ...x,
        scans: x.scans.map((sc, i) => (i === si ? { ...sc, variants: [...sc.variants, { name, frames }] } : sc)),
      }));
      set({ rowSel: { s: si, v: scan.variants.length } });
      s.toast(`Added “${name}” to ${scan.name}`);
    },
    askDelVar() {
      const s = get();
      const scan = curRoll(s).scans[s.rowSel.s];
      if (!scan) return;
      if (scan.variants.length < 2) {
        s.toast(`${scan.name} has one variant — a scan needs at least one`);
        return;
      }
      set({ overlay: 'delVar' });
    },
    delVar() {
      const s = get();
      const r = curRoll(s);
      const sel = s.rowSel;
      const scan = r.scans[sel.s];
      if (!scan || scan.variants.length < 2) return;
      const name = scan.variants[sel.v].name;
      const pick = { ...r.pick };
      if (pick.s === sel.s) {
        if (pick.v === sel.v) pick.v = sel.v === 0 ? 0 : sel.v - 1;
        else if (pick.v > sel.v) pick.v--;
      }
      const scans = r.scans.map((x, i) =>
        i === sel.s ? { ...x, variants: x.variants.filter((_, vi) => vi !== sel.v) } : x,
      );
      set((st) => ({
        overlay: null,
        rowSel: { s: sel.s, v: Math.max(0, sel.v - 1) },
        undoStack: withUndo(st, r),
        rolls: st.rolls.map((x) => (x.id === r.id ? { ...x, scans, pick } : x)),
      }));
      s.toast(`Deleted “${name}” · Ctrl Z to undo`);
    },
    openSelVariant() {
      const s = get();
      s.openVariant(s.rollId, s.rowSel);
    },
    removeCur() {
      const id = get().rollId;
      set((s) => ({ overlay: null, screen: 'library', rolls: s.rolls.filter((x) => x.id !== id) }));
      get().toast('Removed from library — files untouched');
    },
    setFormFocus(formFocus) {
      if (get().formFocus !== formFocus) set({ formFocus });
    },

    // ---- stock picker --------------------------------------------------------

    stockFocus(target) {
      set({ stock: { open: true, target, q: '', hi: 0 } });
    },
    stockQuery(q) {
      set((s) => ({ stock: { ...s.stock, q, hi: 0, open: true } }));
    },
    stockMove(delta, count) {
      set((s) => ({ stock: { ...s.stock, hi: Math.max(0, Math.min(count - 1, s.stock.hi + delta)) } }));
    },
    stockClose() {
      set((s) => ({ stock: { ...s.stock, open: false } }));
    },
    stockPick(st) {
      const s = get();
      if (s.stock.target === 'roll')
        s.setRoll(curRoll(s).id, { stock: st.name, process: st.process, iso: st.iso, bw: st.process === 'B&W' });
      else s.impSet({ stock: st.name, process: st.process, iso: st.iso });
      set((x) => ({ stock: { ...x.stock, open: false, q: '' } }));
      if (st.process === 'E-6') s.toast('E-6 slide film is not supported yet — conversion will treat it as C-41');
      blurActive();
    },
    stockCustom() {
      const q = get().stock.q.trim() || 'Custom stock';
      get().stockPick({ name: q, process: 'C-41', iso: 400 });
      get().toast(`Added custom stock “${q}”`);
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
    dpSet(t, field, value) {
      if (t === 'roll') {
        const r = curRoll(get());
        const patch: Partial<Roll> = { [field]: value };
        if (field === 'from') {
          const d = parseDay(value);
          patch.shotSort = d ? isoDay(d) : r.shotSort;
        }
        get().setRoll(r.id, patch);
      } else get().impSet({ [field]: value });
    },
    dpPick(d) {
      const s = get();
      const dp = s.dp;
      if (!dp) return;
      const v = dateValues(dp.t);
      const value = formatDay(d);
      if (dp.field === 'from') {
        s.dpSet(dp.t, 'from', value);
        const to = parseDay(v.to);
        if (to && to < d) s.dpSet(dp.t, 'to', '');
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
        if (from && d < from) {
          // An end before the start swaps the two.
          s.dpSet(dp.t, 'from', value);
          s.dpSet(dp.t, 'to', formatDay(from));
        } else s.dpSet(dp.t, 'to', value);
        set({ dp: null });
        blurActive();
      }
    },

    // ---- import --------------------------------------------------------------

    impSet(p) {
      set((s) => ({ imp: { ...s.imp, ...p } }));
    },
    impNext() {
      const s = get();
      const im = s.imp;
      if (im.step === 0 && !im.folder) {
        s.impSet({ folder: MOCK_FOLDER.path });
        return;
      }
      if (im.step < 3) {
        s.impSet({ step: im.step + 1 });
        return;
      }
      if (im.step === 3) {
        s.impSet({ step: 4, progress: 0 });
        stopImport();
        importTimer = setInterval(() => {
          const p = get().imp.progress;
          if (p >= MOCK_FOLDER.frameCount) {
            stopImport();
            return;
          }
          get().impSet({ progress: p + 1 });
        }, 110);
        return;
      }
      if (im.step === 4 && im.progress >= MOCK_FOLDER.frameCount) finishImport();
    },
    impPrev() {
      const im = get().imp;
      if (im.step > 0 && im.step < 4) get().impSet({ step: im.step - 1 });
    },

    // ---- overlays ------------------------------------------------------------

    setOverlay(overlay) {
      set({ overlay });
    },
    openExport() {
      const s = get();
      if (s.screen === 'library') {
        const lib = libList(s);
        const r = lib[Math.min(s.libSel, lib.length - 1)];
        if (!r) return;
        set({ rollId: r.id });
      } else if (curRoll(s).offline) {
        s.toast('Roll is offline — locate the drive to export');
        return;
      }
      set({ overlay: 'export' });
    },
    doExport(all) {
      const s = get();
      const n = exportCount(curFrames(s), all);
      set({ overlay: null });
      s.toast(`Exporting ${n} frames → ${curRoll(s).path}/export`);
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
    navHistory.push({ screen: prev.screen, rollId: prev.rollId });
    if (navHistory.length > 50) navHistory.shift();
  }
  popping = false;
});

/** Reset to the seed state (tests). */
export function resetApp() {
  stopImport();
  clearTimeout(toastTimer);
  navHistory.length = 0;
  popping = false;
  useApp.setState(initialState());
}
