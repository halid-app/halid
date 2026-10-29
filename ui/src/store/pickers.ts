// The stock and date pickers, a slice of the app store: for the roll page's
// metadata and the import's. The stock picker searches the catalog and the
// custom stocks, and adds one (FR-LIB-03); the date picker sets the shot
// dates, a single day or a range.
import type { Process, RollEntry, RollId, RollPatch, ShotDates, Stock } from '../backend/contract.gen';
import { addDays, addMonths, formatDay, parseDay, showDay, toIso } from '../domain/dates';
import { PROCESS_NOTICES } from '../domain/stocks';
import { clampIndex } from '../lib/lists';
import { blurActive, focusById, IDS } from './dom';
import type { ImportState } from './import';
import type { SliceHost } from './slice';

/** Whose stock and shot dates the pickers set: the roll page's roll, or the import's. */
export type PickerTarget = 'roll' | 'import';
export type DateField = 'from' | 'to';

export interface DatePickerState {
  target: PickerTarget;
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
  target: PickerTarget;
  /** "+ Add custom stock" open: the stock being entered (FR-LIB-03). */
  custom: CustomStockDraft | null;
}

/** A custom stock as typed: its ISO as text, digits only. */
export interface CustomStockDraft {
  name: string;
  process: Process;
  iso: string;
}

export interface PickerState {
  stock: StockPickerState;
  dp: DatePickerState | null;
}

export const initialPickers = (): PickerState => ({
  stock: { open: false, q: '', hi: 0, target: 'roll', custom: null },
  dp: null,
});

/** The film speed in a stock's name, as "Lomo 400" has: a guess for its ISO. */
const isoInName = (name: string) => /\b(\d{2,5})\b/.exec(name)?.[1] ?? '';

export interface PickerActions {
  stockFocus(target: PickerTarget): void;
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

  dpOpen(target: PickerTarget, field: DateField): void;
  dpClose(): void;
  dpMove(days: number, months: number): void;
  dpPick(d: Date): void;
  /** A date typed into a field, or cleared (""). */
  dpSet(target: PickerTarget, field: DateField, value: string): void;
  /** Both shot dates at once ("" for none). */
  setDates(target: PickerTarget, from: string, to: string): void;
}

/** What the pickers need from the app store they live in. */
export interface PickerHost extends SliceHost<PickerState & { imp: ImportState }, Partial<PickerState>> {
  /** The roll on show. */
  roll(): RollEntry | undefined;
  /** Whether the roll on show was shot on a single day, as the roll page has it. */
  singleDay(r: RollEntry | undefined): boolean;
  setRoll(id: RollId, patch: RollPatch): void;
  impSet(p: Partial<ImportState>): void;
}

/** What the pickers read and set of a target. */
interface Target {
  /** The shot dates as its fields show them, and whether it's shot on a single day. */
  dates(): { from: string; to: string; single: boolean };
  setStock(st: Stock): void;
  /** Both shot dates ("" for none), as typed. */
  setDates(from: string, to: string): void;
  /** A date half typed: kept as typed, or nothing yet. */
  draft(field: DateField, value: string): void;
}

const today = () => {
  const d = new Date();
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
};

export function pickerActions(host: PickerHost): PickerActions {
  const stock = () => host.state().stock;

  const targets: Record<PickerTarget, Target> = {
    // The roll page's: its metadata, the shot dates as the core keeps them.
    roll: {
      dates() {
        const r = host.roll();
        const single = host.singleDay(r);
        return { from: showDay(r?.shot.start), to: single ? '' : showDay(r?.shot.end), single };
      },
      setStock(st) {
        const r = host.roll();
        if (r) host.setRoll(r.id, { stock: st });
      },
      setDates(from, to) {
        const r = host.roll();
        if (!r) return;
        const shot: ShotDates = {};
        const start = toIso(from);
        const end = host.singleDay(r) ? null : toIso(to);
        if (start) shot.start = start;
        if (end) shot.end = end;
        host.setRoll(r.id, { shot });
      },
      draft() {},
    },
    // The import's: the dates as typed, until the import.
    import: {
      dates() {
        const { imp } = host.state();
        return { from: imp.from, to: imp.to, single: false };
      },
      setStock: (st) => host.impSet({ stock: st }),
      setDates: (from, to) => host.impSet({ from, to }),
      draft: (field, value) => host.impSet({ [field]: value }),
    },
  };

  const stockPick = (st: Stock) => {
    targets[stock().target].setStock(st);
    host.set({ stock: { ...stock(), open: false, q: '', custom: null } });
    const notice = PROCESS_NOTICES[st.process];
    if (notice) host.toast(notice);
    blurActive();
  };

  const setDates = (target: PickerTarget, from: string, to: string) => targets[target].setDates(from, to);

  return {
    stockFocus(target) {
      host.set({ stock: { open: true, target, q: '', hi: 0, custom: null } });
    },
    stockQuery(q) {
      host.set({ stock: { ...stock(), q, hi: 0, open: true } });
    },
    stockMove(delta, count) {
      host.set({ stock: { ...stock(), hi: clampIndex(stock().hi + delta, count) } });
    },
    stockClose() {
      host.set({ stock: { ...stock(), open: false, custom: null } });
    },
    stockPick,
    stockCustom() {
      const name = stock().q.trim();
      host.set({ stock: { ...stock(), open: true, custom: { name, process: 'c41', iso: isoInName(name) } } });
    },
    stockCustomSet(p) {
      const s = stock();
      if (s.custom) host.set({ stock: { ...s, custom: { ...s.custom, ...p } } });
    },
    async stockCustomAdd() {
      const draft = stock().custom;
      if (!draft) return;
      const iso = draft.iso ? Number(draft.iso) : undefined;
      const reply = await host.send({ type: 'addCustomStock', name: draft.name, process: draft.process, iso });
      if (reply?.type !== 'stock') return;
      stockPick(reply.stock);
      host.toast(`Added custom stock “${reply.stock.name}”`);
    },
    stockCustomCancel() {
      host.set({ stock: { ...stock(), custom: null } });
    },

    dpOpen(target, field) {
      const dp = host.state().dp;
      if (dp && dp.target === target && dp.field === field) return;
      const v = targets[target].dates();
      const d = parseDay(v[field]) ?? parseDay(v.from) ?? today();
      host.set({ dp: { target, field, month: d, hi: d } });
    },
    dpClose() {
      if (host.state().dp) host.set({ dp: null });
    },
    dpMove(days, months) {
      const dp = host.state().dp;
      if (!dp) return;
      let d = dp.hi;
      if (months) d = addMonths(d, months);
      if (days) d = addDays(d, days);
      host.set({ dp: { ...dp, hi: d, month: d } });
    },
    setDates,
    dpSet(target, field, value) {
      // A date half typed changes nothing yet; an empty field clears it.
      if (value.trim() && !parseDay(value)) return targets[target].draft(field, value);
      const v = targets[target].dates();
      setDates(target, field === 'from' ? value : v.from, field === 'to' ? value : v.to);
    },
    dpPick(d) {
      const dp = host.state().dp;
      if (!dp) return;
      const v = targets[dp.target].dates();
      const value = formatDay(d);
      if (dp.field === 'from') {
        const to = parseDay(v.to);
        setDates(dp.target, value, to && to < d ? '' : v.to);
        if (v.single) {
          host.set({ dp: null });
          blurActive();
          return;
        }
        // Picking the start moves on to the end field.
        host.set({ dp: { ...dp, field: 'to', hi: d, month: d } });
        focusById(IDS.dateInput(dp.target, 'to'));
      } else {
        const from = parseDay(v.from);
        // An end before the start swaps the two.
        if (from && d < from) setDates(dp.target, value, formatDay(from));
        else setDates(dp.target, v.from, value);
        host.set({ dp: null });
        blurActive();
      }
    },
  };
}
