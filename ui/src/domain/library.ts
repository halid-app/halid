// The library's search, filters and sort orders (FR-LIB-09, FR-LIB-10), each
// defined once. A filter (facet) lists its options and what each one
// matches; the filter bar and the command palette are drawn from FACETS, and
// the sort menu from SORTS, so adding one here adds it everywhere.
import { searchWords } from '../lib/search';
import { fmt } from './formats';
import { isDone } from './rolls';
import type { Roll } from './types';

// ---- filters --------------------------------------------------------------------

export interface FacetOption {
  value: string;
  /** As the filter bar shows it: "In progress". */
  label: string;
  /** Inside a sentence, as in the palette's "Filter status in progress". Defaults to the label. */
  phrase?: string;
  match: (r: Roll) => boolean;
}

interface Facet<K extends string> {
  key: K;
  label: string;
  /** The options: fixed, or drawn from the library (stocks, cameras, years). */
  options: (rolls: readonly Roll[]) => FacetOption[];
}

const facet = <K extends string>(key: K, label: string, options: Facet<K>['options']): Facet<K> => ({
  key,
  label,
  options,
});

const option = (value: string, label: string, match: FacetOption['match'], phrase?: string): FacetOption => ({
  value,
  label,
  match,
  phrase,
});

/** One option per value of `get` found in the library, A–Z or newest first. */
const distinct =
  (get: (r: Roll) => string, order: 'asc' | 'desc' = 'asc') =>
  (rolls: readonly Roll[]) => {
    const values = [...new Set(rolls.map(get))].filter(Boolean).sort();
    if (order === 'desc') values.reverse();
    return values.map((v) => option(v, v, (r) => get(r) === v));
  };

export const shotYear = (r: Roll) => r.shotSort.slice(0, 4);

export const FACETS = [
  facet('process', 'Process', () => [
    option('C-41', 'C-41', (r) => r.process === 'C-41'),
    option('B&W', 'B&W', (r) => r.process === 'B&W'),
  ]),
  facet('format', 'Format', () => [
    option('35mm', '35mm', (r) => fmt(r).film === '35mm'),
    option('120', '120', (r) => fmt(r).film === '120'),
  ]),
  // One switch in the bar, but three separate questions: an offline roll is also in progress or done.
  facet('status', 'Status', () => [
    option('progress', 'In progress', (r) => !isDone(r), 'in progress'),
    option('done', 'Done', isDone, 'done'),
    option('offline', 'Offline', (r) => r.offline, 'offline'),
  ]),
  facet(
    'stock',
    'Stock',
    distinct((r) => r.stock),
  ),
  facet(
    'camera',
    'Camera',
    distinct((r) => r.camera),
  ),
  facet('year', 'Year', distinct(shotYear, 'desc')),
] as const;

export type FacetKey = (typeof FACETS)[number]['key'];

/** The chosen option per filter; a filter that's not set doesn't narrow the list. */
export type Filters = Partial<Record<FacetKey, string>>;

export const activeFilterCount = (f: Filters) => Object.values(f).filter(Boolean).length;

/** A roll passes when it matches the chosen option of every set filter. */
function filterMatcher(rolls: readonly Roll[], filters: Filters) {
  const tests = FACETS.flatMap((f) => {
    const value = filters[f.key];
    if (!value) return [];
    // A value no roll has any more (its last roll was removed) matches nothing.
    return [f.options(rolls).find((o) => o.value === value)?.match ?? (() => false)];
  });
  return (r: Roll) => tests.every((t) => t(r));
}

// ---- search -----------------------------------------------------------------------

/** What the library search looks in. */
const SEARCH_FIELDS = [
  (r: Roll) => r.name,
  (r: Roll) => r.stock,
  (r: Roll) => r.camera,
  (r: Roll) => r.lens,
  (r: Roll) => r.notes,
];

// ---- sort orders --------------------------------------------------------------------

interface Criterion {
  get: (r: Roll) => string | number;
  desc?: boolean;
}

interface SortOrder<K extends string> {
  key: K;
  label: string;
  /** Compared in turn; later criteria break ties. */
  by: Criterion[];
}

const sortOrder = <K extends string>(key: K, label: string, by: Criterion[]): SortOrder<K> => ({ key, label, by });

const lastScanDate = (r: Roll) => r.scans.reduce((last, s) => (s.dateSort > last ? s.dateSort : last), '');

/** Newest first; rolls shot on the same day by their order that day, latest first. */
const NEWEST_SHOT: Criterion[] = [
  { get: (r) => r.shotSort, desc: true },
  { get: (r) => r.seq ?? 0, desc: true },
];

export const SORTS = [
  sortOrder('shot', 'Shot date', NEWEST_SHOT),
  sortOrder('scan', 'Scan date', [{ get: lastScanDate, desc: true }, ...NEWEST_SHOT]),
  sortOrder('stock', 'Stock', [{ get: (r) => r.stock }, ...NEWEST_SHOT]),
  sortOrder('name', 'Name', [{ get: (r) => r.name }, ...NEWEST_SHOT]),
] as const;

export type SortKey = (typeof SORTS)[number]['key'];

const compare = (a: string | number, b: string | number) =>
  typeof a === 'number' && typeof b === 'number' ? a - b : String(a).localeCompare(String(b));

function sortRolls(list: readonly Roll[], key: SortKey): Roll[] {
  const by = (SORTS.find((s) => s.key === key) ?? SORTS[0]).by;
  // Each roll's sort values are worked out once, not on every comparison.
  const keyed = list.map((r) => ({ r, values: by.map((c) => c.get(r)) }));
  keyed.sort((a, b) => {
    for (let i = 0; i < by.length; i++) {
      const d = compare(a.values[i], b.values[i]);
      if (d) return by[i].desc ? -d : d;
    }
    return 0;
  });
  return keyed.map((k) => k.r);
}

// ---- the list ----------------------------------------------------------------------

export interface LibraryQuery {
  search: string;
  filters: Filters;
  sort: SortKey;
}

/** The rolls the library shows: filtered, searched, then sorted. */
export function libraryList(rolls: readonly Roll[], q: LibraryQuery): Roll[] {
  const found = searchWords(rolls.filter(filterMatcher(rolls, q.filters)), q.search, SEARCH_FIELDS);
  return sortRolls(found, q.sort);
}
