// Dates are stored as ISO dates (`2026-08-12`) and shown and typed as "12 Aug 2026".
import { addDays, addMonths, format, isSameDay, startOfMonth, startOfWeek } from 'date-fns';
import type { IsoDate, IsoDateTime, ShotDates } from '../backend/contract.gen';

const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'];

/** Parse "12 Aug 2026" (or "12 August 2026"); null when it isn't a date. */
export function parseDay(s: string | undefined | null): Date | null {
  const m = /^\s*(\d{1,2})\s+([A-Za-z]{3})[a-z]*\s+(\d{4})\s*$/.exec(s ?? '');
  if (!m) return null;
  const mi = MONTHS.indexOf(m[2].toLowerCase());
  if (mi < 0) return null;
  const d = new Date(+m[3], mi, +m[1]);
  return d.getMonth() === mi ? d : null;
}

export const formatDay = (d: Date) => format(d, 'd MMM yyyy');

/** Typed, but not a date it reads: nothing typed is no date. */
export const unreadDay = (s: string) => s.trim() !== '' && !parseDay(s);

/** The form a date is typed in, as today: "28 Nov 2026". */
export const dayForm = () => formatDay(new Date());
const isoDay = (d: Date): IsoDate => format(d, 'yyyy-MM-dd');
export const monthTitle = (d: Date) => format(d, 'MMMM yyyy');

/** An ISO date as a local day. */
const fromIso = (iso: IsoDate) => {
  const [y, m, d] = iso.split('-').map(Number);
  return new Date(y, m - 1, d);
};

/** "2026-08-12" → "12 Aug 2026"; nothing → "". */
export const showDay = (iso: IsoDate | null | undefined) => (iso ? formatDay(fromIso(iso)) : '');

/** "2026-08-12" → "Aug 2026". */
export const showMonth = (iso: IsoDate) => format(fromIso(iso), 'MMM yyyy');

/** "22 Sep 2026" → "2026-09-22"; null when it isn't a date. */
export const toIso = (text: string): IsoDate | null => {
  const d = parseDay(text);
  return d ? isoDay(d) : null;
};

/** A capture time's day and minute: ["22 Sep 2026", "14:02"]. */
export const showTime = (t: IsoDateTime): [string, string] => [showDay(t.slice(0, 10)), t.slice(11, 16)];

/** A moment in seconds since 1970, as a file's time: "10 Nov 2026 · 20:50", in local time. */
export const showMoment = (secs: number) => format(new Date(secs * 1000), 'd MMM yyyy · HH:mm');
export const showSavedDay = (secs: number) => formatDay(new Date(secs * 1000));

/** "12–19 Aug 2026", "3 Jul 2026", "28 Aug 2026 – 2 Sep 2026" or "no shot date". */
export function shotText(shot: ShotDates): string {
  if (!shot.start) return 'no shot date';
  const from = showDay(shot.start);
  if (!shot.end || shot.end === shot.start) return from;
  const to = showDay(shot.end);
  const a = from.split(' ');
  const b = to.split(' ');
  if (a[1] === b[1] && a[2] === b[2]) return `${a[0]}–${b[0]} ${a[1]} ${a[2]}`;
  return `${from} – ${to}`;
}

export interface CalendarDay {
  date: Date;
  inMonth: boolean;
}

/** A Monday-first 7×6 grid for the month containing `month`. */
export function calendarGrid(month: Date): CalendarDay[] {
  const first = startOfMonth(month);
  const start = startOfWeek(first, { weekStartsOn: 1 });
  return Array.from({ length: 42 }, (_, i) => {
    const date = addDays(start, i);
    return { date, inMonth: date.getMonth() === first.getMonth() };
  });
}

export { addDays, addMonths, isSameDay };
