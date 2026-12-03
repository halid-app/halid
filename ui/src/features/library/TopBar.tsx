import { runCommand } from '../../commands';
import { activeFilterCount, SORT_KEYS, SORTS } from '../../domain/library';
import { keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { Button, ButtonKey, KeyCap, Segmented, Select } from '../../ui';

const VIEWS = [
  { value: 'strips', label: 'Strips' },
  { value: 'sleeve', label: 'Sleeves' },
] as const;

/** An empty library has nothing to view, sort, search or filter: only Import. */
export function TopBar({ count, empty = false }: { count: string; empty?: boolean }) {
  const libView = useApp((s) => s.libView);
  const sort = useApp((s) => s.query.sort);
  const search = useApp((s) => s.query.search);
  const filters = useApp((s) => s.libFilters);
  const n = useApp((s) => activeFilterCount(s.query.filters));
  const setSearch = useApp.getState().setSearch;
  // A header's buttons are clicked; their keys do the rest. Sort and the search are its inputs (SPEC FR-KEY-10).
  const importButton = (
    <Button variant="primary" tabIndex={-1} className="px-3.5" onClick={() => runCommand('import.open')}>
      Import
      <ButtonKey>{keyLabel('import.open')}</ButtonKey>
    </Button>
  );
  if (empty)
    return (
      <div
        data-component="TopBar"
        className="flex h-top-bar flex-none items-center gap-4 border-b border-line-subtle px-6"
      >
        <div className="font-mono text-caption leading-none font-semibold tracking-[.16em] text-fg">LIBRARY</div>
        <div className="flex-1" />
        {importButton}
      </div>
    );
  // A narrow bar drops, whole and in this order: the Sort label, the count, the search's key.
  return (
    <div
      data-component="TopBar"
      className="@container flex h-top-bar flex-none items-center gap-4 border-b border-line-subtle px-6"
    >
      <div className="font-mono text-caption leading-none font-semibold tracking-[.16em] text-fg">LIBRARY</div>
      <Segmented
        options={VIEWS}
        value={libView}
        onChange={(view) => runCommand('library.setView', { view })}
        aria-label="Library view"
        keyed
      />
      <div className="flex items-center gap-2 text-small text-fg-tertiary">
        <span className="@max-6xl:hidden">Sort</span>
        <Select
          value={sort}
          onChange={(e) => {
            const chosen = SORT_KEYS.find((k) => k === e.target.value);
            if (chosen) runCommand('library.setSort', { sort: chosen });
          }}
          aria-label="Sort"
        >
          {SORT_KEYS.map((k) => (
            <option key={k} value={k}>
              {SORTS[k]}
            </option>
          ))}
        </Select>
      </div>
      <label className="flex h-7 w-90 min-w-0 items-center rounded-control border border-line bg-field focus-within:border-accent">
        <KeyCap size="sm" className="ml-2.5 @max-4xl:hidden">
          {keyLabel('library.search')}
        </KeyCap>
        <input
          id={IDS.librarySearch}
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          data-key-scope="librarySearch"
          placeholder="Search names, stocks, cameras, lenses, notes"
          className="h-full min-w-0 flex-1 bg-transparent px-2.5 text-control text-ellipsis text-fg outline-none"
        />
      </label>
      <Button
        size="26"
        variant={filters || n ? 'outline' : 'quiet'}
        aria-pressed={filters || n > 0}
        tabIndex={-1}
        onClick={() => runCommand('library.toggleFilters')}
      >
        Filter
        {n > 0 && <span className="font-mono text-caption font-medium text-accent">{n}</span>}
        <ButtonKey>{keyLabel('library.toggleFilters')}</ButtonKey>
      </Button>
      <div className="flex-1" />
      <span className="font-mono text-small whitespace-nowrap text-fg-tertiary tabular-nums @max-5xl:hidden">
        {count}
      </span>
      {importButton}
    </div>
  );
}
