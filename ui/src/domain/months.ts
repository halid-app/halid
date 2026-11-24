// The library's months (FR-LIB-14): sorted by a date, its rolls fall into
// the month of that date, newest first, and those without it come last.
// The core groups them (halid-state's query.rs); the words are the UI's.
import type { LibraryView, Sort } from '../backend/contract.gen';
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

const UNDATED: Partial<Record<Sort, string>> = { shot: 'No shot date', scan: 'No scan date' };

/** The months of the library's view; null when it isn't sorted by a date. */
export function libraryMonths(view: LibraryView | null | undefined): Month[] | null {
  if (!view?.months) return null;
  let first = 0;
  return view.months.map(({ month, rolls }) => {
    const key = month ? `${month.year}-${String(month.month).padStart(2, '0')}` : '';
    const label = key ? showMonth(`${key}-01`) : (UNDATED[view.query.sort] ?? '');
    first += rolls;
    return { key, label, first: first - rolls, count: rolls };
  });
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
