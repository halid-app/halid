// The library's filter and sort labels (FR-LIB-09, -10): typed by the backend's, so one without a label fails.
import type { FilterValues, Filters, LibraryQuery, Sort } from '../backend/contract.gen';

export type FilterKey = keyof Filters;
type Value<K extends FilterKey> = NonNullable<Filters[K]>;

export interface FilterOption<K extends FilterKey = FilterKey> {
  value: Value<K>;
  /** As the filter bar shows it: "In progress". */
  label: string;
  /** Inside a sentence, as in the palette's "Filter status in progress". Defaults to the label. */
  phrase?: string;
}

interface FilterSpec<K extends FilterKey> {
  label: string;
  control: 'segmented' | 'select';
  numeric?: boolean;
  /** The options: fixed, or the values the library holds (stocks, cameras, years). */
  options: (values: FilterValues) => FilterOption<K>[];
}

const option = <K extends FilterKey>(value: Value<K>, label: string, phrase?: string): FilterOption<K> => ({
  value,
  label,
  phrase,
});

export const FILTERS = {
  process: {
    label: 'Process',
    control: 'segmented',
    options: () => [option<'process'>('c41', 'C-41'), option<'process'>('bw', 'B&W')],
  },
  format: {
    label: 'Format',
    control: 'segmented',
    options: () => [option<'format'>('35mm', '35mm'), option<'format'>('120', '120')],
  },
  // One switch in the bar, but three separate questions: an offline roll is also in progress or done.
  status: {
    label: 'Status',
    control: 'segmented',
    options: () => [
      option<'status'>('inProgress', 'In progress', 'in progress'),
      option<'status'>('done', 'Done', 'done'),
      option<'status'>('offline', 'Offline', 'offline'),
    ],
  },
  stock: { label: 'Stock', control: 'select', options: (v) => v.stocks.map((s) => option<'stock'>(s.id, s.name)) },
  camera: { label: 'Camera', control: 'select', options: (v) => v.cameras.map((c) => option<'camera'>(c, c)) },
  year: {
    label: 'Year',
    control: 'select',
    numeric: true,
    options: (v) => v.years.map((y) => option<'year'>(y, String(y))),
  },
} satisfies { [K in FilterKey]: FilterSpec<K> };

/** In the filter bar's order. */
export const FILTER_KEYS = Object.keys(FILTERS) as FilterKey[];

export const NO_VALUES: FilterValues = { stocks: [], cameras: [], years: [] };

export const NO_FILTERS = Object.fromEntries(FILTER_KEYS.map((k) => [k, null])) as unknown as Filters;

export const SORTS = {
  shot: 'Shot date',
  scan: 'Scan date',
  stock: 'Stock',
  name: 'Name',
} as const satisfies Record<Sort, string>;

export const SORT_KEYS = Object.keys(SORTS) as Sort[];

export const DEFAULT_QUERY: LibraryQuery = { search: '', filters: NO_FILTERS, sort: 'shot' };

export const activeFilterCount = (f: Filters) => FILTER_KEYS.filter((k) => f[k] !== null).length;

/** A filter's options, untyped: for the controls that list any filter. */
export const filterOptions = (key: FilterKey, values: FilterValues): FilterOption[] =>
  (FILTERS[key].options as (v: FilterValues) => FilterOption[])(values);

export const isFiltered = (q: LibraryQuery) => q.search.trim() !== '' || activeFilterCount(q.filters) > 0;

const NUMBER = new Intl.NumberFormat('en-GB');
const counted = (n: number, one: string) => `${NUMBER.format(n)} ${n === 1 ? one : `${one}s`}`;

/** The top bar's count: "1,200 rolls · 10,800 frames", or "2 of 6 rolls · 48 frames" while filtered. */
export const countText = (shown: number, total: number, frames: number, filtered: boolean) =>
  `${filtered ? `${NUMBER.format(shown)} of ${counted(total, 'roll')}` : counted(shown, 'roll')} · ${counted(frames, 'frame')}`;

/** What is filtering, for "No rolls match": “portra” · Process: B&W. */
export const filteringText = (q: LibraryQuery, values: FilterValues) =>
  [
    q.search.trim() && `“${q.search.trim()}”`,
    ...FILTER_KEYS.flatMap((key) => {
      const value = q.filters[key];
      if (value === null) return [];
      const label = filterOptions(key, values).find((o) => o.value === value)?.label ?? String(value);
      return [`${FILTERS[key].label}: ${label}`];
    }),
  ]
    .filter(Boolean)
    .join(' · ');
