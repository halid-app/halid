// The library's months (FR-LIB-14): sorted by a date, its rolls fall into
// the month of that date, newest first, and those without it come last, as
// the backend sorts them (halid-state's query.rs).
import type { IsoDate, RollEntry, Sort } from '../backend/contract.gen';
import { showMonth } from './dates';

export interface Month {
  /** "2026-08", or "" for the rolls without the date. */
  key: string;
  /** "Aug 2026", "No shot date". */
  label: string;
  /** Its first roll in the list. */
  first: number;
  count: number;
}

/** The date each date sort orders a roll by: its first shot day, or its latest scan's day. */
const DATE_OF: Partial<Record<Sort, (r: RollEntry) => IsoDate | null>> = {
  shot: (r) => r.shot.start ?? null,
  scan: (r) =>
    r.scans.reduce<IsoDate | null>((last, s) => {
      const d = s.summary?.scanDate ?? null;
      return d && (!last || d > last) ? d : last;
    }, null),
};

const UNDATED: Partial<Record<Sort, string>> = { shot: 'No shot date', scan: 'No scan date' };

/** The months of `list`, sorted by `sort`; null when it isn't a date sort. */
export function libraryMonths(list: readonly RollEntry[], sort: Sort): Month[] | null {
  const dateOf = DATE_OF[sort];
  if (!dateOf) return null;
  const months: Month[] = [];
  list.forEach((roll, i) => {
    const date = dateOf(roll);
    const key = date?.slice(0, 7) ?? '';
    const last = months.at(-1);
    if (last?.key === key) last.count++;
    else months.push({ key, label: date ? showMonth(date) : UNDATED[sort]!, first: i, count: 1 });
  });
  return months;
}

/** The month roll `i` is in. */
export function monthOf(months: readonly Month[], i: number): number {
  let m = 0;
  while (m + 1 < months.length && months[m + 1].first <= i) m++;
  return m;
}

/** A long library gets the month rail: more than ten rolls, over two months or more. */
export const wantsRail = (months: readonly Month[] | null, count: number) =>
  !!months && months.length > 1 && count > 10;
