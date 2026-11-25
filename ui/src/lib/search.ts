import { matchSorter, rankings, type KeyOption } from 'match-sorter';

export { rankings };
export type Ranking = (typeof rankings)[keyof typeof rankings];

/** Every word of `query` matched, best first by match-sorter's ranking down to `threshold`; ties keep input order. */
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
