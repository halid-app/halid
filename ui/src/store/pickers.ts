// The stock and date pickers, a slice of the app store: for the roll page's
// metadata and the import's. The stock picker searches the catalog and the
// custom stocks, and adds one (FR-LIB-03); the date picker sets the shot
// dates, a single day or a range.
import type { Process, Reply, Request, RollEntry, RollId, RollPatch, ShotDates, Stock } from '../backend/contract.gen';
import { addDays, addMonths, formatDay, parseDay, showDay, toIso } from '../domain/dates';
import { PROCESS_NOTICES } from '../domain/stocks';
import { blurActive, focusById, IDS } from './dom';
import type { ImportState } from './import';
import type { Messages } from './messages';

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

  dpOpen(t: DateTarget, field: DateField): void;
  dpClose(): void;
  dpMove(days: number, months: number): void;
  dpPick(d: Date): void;
  /** A date typed into a field, or cleared (""). */
  dpSet(t: DateTarget, field: DateField, value: string): void;
  /** Both shot dates at once ("" for none). */
  setDates(t: DateTarget, from: string, to: string): void;
}

/** What the pickers need from the app store they live in. */
export interface PickerHost {
  state(): PickerState & { imp: ImportState };
  set(p: Partial<PickerState>): void;
  send(command: Request, messages?: Messages): Promise<Reply | null>;
  toast(msg: string): void;
  /** The roll on show. */
  roll(): RollEntry | undefined;
  /** Whether the roll on show was shot on a single day, as the roll page has it. */
  singleDay(r: RollEntry | undefined): boolean;
  setRoll(id: RollId, patch: RollPatch): void;
  impSet(p: Partial<ImportState>): void;
}

const today = () => {
  const d = new Date();
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
};

export function pickerActions(host: PickerHost): PickerActions {
  const stock = () => host.state().stock;

  const dateValues = (t: DateTarget) => {
    if (t === 'roll') {
      const r = host.roll();
      const single = host.singleDay(r);
      return { from: showDay(r?.shot.start), to: single ? '' : showDay(r?.shot.end), single };
    }
    const { imp } = host.state();
    return { from: imp.from, to: imp.to, single: false };
  };

  const stockPick = (st: Stock) => {
    const r = host.roll();
    if (stock().target === 'roll') {
      if (r) host.setRoll(r.id, { stock: st });
    } else host.impSet({ stock: st });
    host.set({ stock: { ...stock(), open: false, q: '', custom: null } });
    const notice = PROCESS_NOTICES[st.process];
    if (notice) host.toast(notice);
    blurActive();
  };

  const setDates = (t: DateTarget, from: string, to: string) => {
    if (t === 'imp') {
      host.impSet({ from, to });
      return;
    }
    const r = host.roll();
    if (!r) return;
    const shot: ShotDates = {};
    const start = toIso(from);
    const end = host.singleDay(r) ? null : toIso(to);
    if (start) shot.start = start;
    if (end) shot.end = end;
    host.setRoll(r.id, { shot });
  };

  return {
    stockFocus(target) {
      host.set({ stock: { open: true, target, q: '', hi: 0, custom: null } });
    },
    stockQuery(q) {
      host.set({ stock: { ...stock(), q, hi: 0, open: true } });
    },
    stockMove(delta, count) {
      host.set({ stock: { ...stock(), hi: Math.max(0, Math.min(count - 1, stock().hi + delta)) } });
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

    dpOpen(t, field) {
      const dp = host.state().dp;
      if (dp && dp.t === t && dp.field === field) return;
      const v = dateValues(t);
      const d = parseDay(v[field]) ?? parseDay(v.from) ?? today();
      host.set({ dp: { t, field, month: d, hi: d } });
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
    dpSet(t, field, value) {
      // A date half typed changes nothing yet; an empty field clears it.
      if (value.trim() && !parseDay(value)) {
        if (t === 'imp') host.impSet({ [field]: value });
        return;
      }
      const v = dateValues(t);
      setDates(t, field === 'from' ? value : v.from, field === 'to' ? value : v.to);
    },
    dpPick(d) {
      const dp = host.state().dp;
      if (!dp) return;
      const v = dateValues(dp.t);
      const value = formatDay(d);
      if (dp.field === 'from') {
        const to = parseDay(v.to);
        setDates(dp.t, value, to && to < d ? '' : v.to);
        if (v.single) {
          host.set({ dp: null });
          blurActive();
          return;
        }
        // Picking the start moves on to the end field.
        host.set({ dp: { ...dp, field: 'to', hi: d, month: d } });
        focusById(IDS.dateInput(dp.t, 'to'));
      } else {
        const from = parseDay(v.from);
        // An end before the start swaps the two.
        if (from && d < from) setDates(dp.t, value, formatDay(from));
        else setDates(dp.t, v.from, value);
        host.set({ dp: null });
        blurActive();
      }
    },
  };
}
