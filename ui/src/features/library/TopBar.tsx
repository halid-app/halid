import { runCommand } from '../../commands';
import { activeFilterCount, SORT_KEYS, SORTS } from '../../domain/library';
import { keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { Button, ButtonKey, MenuValue, Readout } from '../../ui';
import { HeaderActions, PageHeader } from '../app/PageHeader';

const VIEWS = [
  { value: 'strips', label: 'Strips' },
  { value: 'sleeve', label: 'Sleeves' },
] as const;

const SORT_OPTIONS = SORT_KEYS.map((k) => ({ value: k, label: SORTS[k] }));

/** An empty library has nothing to lay out, sort, search or filter, and the page's own Import is the one to press. */
export function TopBar({ count, empty = false }: { count: string; empty?: boolean }) {
  const libView = useApp((s) => s.libView);
  const sort = useApp((s) => s.query.sort);
  const search = useApp((s) => s.query.search);
  const filters = useApp((s) => s.libFilters);
  const n = useApp((s) => activeFilterCount(s.query.filters));
  const inProgress = useData((d) => d.view?.inProgress ?? 0);
  const onlyInProgress = useApp((s) => s.query.filters.status === 'inProgress');
  const setSearch = useApp.getState().setSearch;
  // Sort and the search are the header's inputs, Tab stops; the rest is clicked or keyed (SPEC FR-KEY-10).
  return (
    <PageHeader component="TopBar">
      <Readout label="Library" className="pl-6" valueClassName="font-semibold text-fg tabular-nums">
        {empty ? 'No rolls yet' : count}
      </Readout>
      {!empty && (
        <>
          <Readout
            label="In progress"
            part="inProgress"
            title={onlyInProgress ? 'Show every roll' : 'Show only the rolls in progress'}
            pressed={onlyInProgress}
            onClick={() => runCommand('library.filter', { status: onlyInProgress ? null : 'inProgress' })}
            valueClassName="tabular-nums"
          >
            <span className={onlyInProgress ? 'text-accent' : undefined}>{inProgress || 'None'}</span>
          </Readout>
          <Readout label="Layout" keyName={keyLabel('library.toggleView')} part="layout">
            <MenuValue
              label="Library layout"
              tabIndex={-1}
              value={libView}
              options={VIEWS}
              onChange={(view) => runCommand('library.setView', { view })}
            />
          </Readout>
          <Readout label="Sort" keyName={keyLabel('library.cycleSort')} part="sort">
            <MenuValue
              label="Sort"
              value={sort}
              options={SORT_OPTIONS}
              onChange={(chosen) => runCommand('library.setSort', { sort: chosen })}
            />
          </Readout>
          <Readout label="Search" keyName={keyLabel('library.search')} className="max-w-100 min-w-30 flex-1">
            <input
              id={IDS.librarySearch}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              data-key-scope="librarySearch"
              placeholder="Names, stocks, cameras, lenses, notes"
              className="h-full min-w-0 flex-1 bg-transparent text-control text-ellipsis text-fg outline-none placeholder:text-fg-faint focus-visible:focus-ring"
            />
          </Readout>
          <Readout
            label="Filter"
            keyName={keyLabel('library.toggleFilters')}
            part="filter"
            title="Show or hide the filters"
            pressed={filters}
            onClick={() => runCommand('library.toggleFilters')}
          >
            <span className={n ? 'text-accent' : undefined}>{n ? `${n} on` : 'None'}</span>
            <span aria-hidden className="font-mono text-caption text-fg-muted">
              {filters ? '▴' : '▾'}
            </span>
          </Readout>
        </>
      )}
      <div className="flex-1" />
      {!empty && (
        <HeaderActions>
          <Button variant="primary" tabIndex={-1} className="px-3.5" onClick={() => runCommand('import.open')}>
            Import <ButtonKey>{keyLabel('import.open')}</ButtonKey>
          </Button>
        </HeaderActions>
      )}
    </PageHeader>
  );
}
