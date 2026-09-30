// Dates are shown and typed as "12 Aug 2026" (handoff: date picker).
import { addDays, addMonths, format, isSameDay, startOfMonth, startOfWeek } from 'date-fns';
import type { Roll } from './types';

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
export const isoDay = (d: Date) => format(d, 'yyyy-MM-dd');
export const monthTitle = (d: Date) => format(d, 'MMMM yyyy');

/** "12–19 Aug 2026", "3 Jul 2026", "28 Aug 2026 – 2 Sep 2026" or "no shot date". */
export function shotText(r: Pick<Roll, 'from' | 'to' | 'single'>): string {
  if (!r.from) return 'no shot date';
  const to = r.single ? '' : r.to;
  if (!to || to === r.from) return r.from;
  const a = r.from.split(' ');
  const b = to.split(' ');
  if (a.length === 3 && b.length === 3 && a[1] === b[1] && a[2] === b[2]) return `${a[0]}–${b[0]} ${a[1]} ${a[2]}`;
  return `${r.from} – ${to}`;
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
