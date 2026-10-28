// Word search: with ranking, for the library search and the command palette;
// as a plain filter, for the shortcut sheet, Keys and the stock picker.
import { matchSorter, rankings, type KeyOption } from 'match-sorter';

export { rankings };
export type Ranking = (typeof rankings)[keyof typeof rankings];

/**
 * The items that match every word of `query` in one of `keys`, best match
 * first (match-sorter's ranking: equal, starts with, a word starts with,
 * contains, …, down to `threshold`). Equal matches keep their input order.
 */
export function searchWords<T>(
  items: readonly T[],
  query: string,
  keys: readonly KeyOption<T>[],
  threshold: Ranking = rankings.CONTAINS,
): T[] {
  const words = query.trim().split(/\s+/).filter(Boolean);
  // The first word ranks the result, so the other words narrow it first.
  return words.reduceRight<T[]>(
    (list, word) => matchSorter(list, word, { keys, threshold, baseSort: (a, b) => a.index - b.index }),
    [...items],
  );
}

/** Whether every word of `query` is in one of the texts, ignoring case. */
export function matchesWords(query: string): (...texts: string[]) => boolean {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return (...texts) => {
    const lower = texts.map((t) => t.toLowerCase());
    return words.every((w) => lower.some((t) => t.includes(w)));
  };
}
