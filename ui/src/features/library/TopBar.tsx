import { runCommand } from '../../commands';
import { activeFilterCount, SORT_KEYS, SORTS } from '../../domain/library';
import { keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { Button, ButtonKey, Segmented, Select } from '../../ui';

const VIEWS = [
  { value: 'strips', label: 'Strips' },
  { value: 'sleeve', label: 'Sleeves' },
] as const;

/** Library top bar (48px). An empty library has nothing to view, sort, search or filter: only Import. */
export function TopBar({ count, empty = false }: { count: string; empty?: boolean }) {
  const libView = useApp((s) => s.libView);
  const sort = useApp((s) => s.query.sort);
  const search = useApp((s) => s.query.search);
  const filters = useApp((s) => s.libFilters);
  const n = useApp((s) => activeFilterCount(s.query.filters));
  const { setLibView, setSort, setSearch } = useApp.getState();
  const importButton = (
    <Button variant="primary" className="px-3.5" onClick={() => runCommand('import.open')}>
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
        <div className="font-mono text-[11px] leading-none font-semibold tracking-[.16em] text-fg">LIBRARY</div>
        <div className="flex-1" />
        {importButton}
      </div>
    );
  return (
    <div
      data-component="TopBar"
      className="flex h-top-bar flex-none items-center gap-4 border-b border-line-subtle px-6"
    >
      <div className="font-mono text-[11px] leading-none font-semibold tracking-[.16em] text-fg">LIBRARY</div>
      <Segmented options={VIEWS} value={libView} onChange={setLibView} aria-label="Library view" />
      <div className="flex items-center gap-2 text-small text-fg-muted">
        <span>Sort</span>
        <Select
          value={sort}
          onChange={(e) => {
            const chosen = SORT_KEYS.find((k) => k === e.target.value);
            if (chosen) setSort(chosen);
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
      <input
        id={IDS.librarySearch}
        value={search}
        onChange={(e) => setSearch(e.target.value)}
        data-key-scope="librarySearch"
        placeholder={`Search names, stocks, cameras, lenses, notes   ${keyLabel('library.search')}`}
        className="h-7 w-[360px] min-w-0 rounded-control border border-line bg-field px-2.5 text-[12.5px] text-fg outline-none focus:border-accent"
      />
      <Button
        size="26"
        variant={filters || n ? 'outline' : 'quiet'}
        aria-pressed={filters || n > 0}
        onClick={() => runCommand('library.toggleFilters')}
      >
        Filter
        {n > 0 && <span className="font-mono text-[11px] font-medium text-accent">{n}</span>}
        <ButtonKey>{keyLabel('library.toggleFilters')}</ButtonKey>
      </Button>
      <div className="flex-1" />
      <span className="font-mono text-small text-fg-muted tabular-nums">{count}</span>
      {importButton}
    </div>
  );
}
