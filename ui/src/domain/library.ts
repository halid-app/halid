// How the library's filters and sort orders are labelled (FR-LIB-09, -10).
// What they match is the backend's (crates/halid-state/src/query.rs); these
// tables are checked against its types, so a filter or sort order added
// there without a label here fails the type check. The filter bar, the sort
// menu and the command palette are all drawn from them.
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
