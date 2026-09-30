import type { SortKey } from '../../domain/types';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { Button, ButtonKey, Segmented, Select } from '../atoms';

const VIEWS = [
  { value: 'strips', label: 'Strips' },
  { value: 'sleeve', label: 'Sleeves' },
] as const;

/** Library top bar (48px). */
export function TopBar({ count }: { count: string }) {
  const libView = useApp((s) => s.libView);
  const sort = useApp((s) => s.sort);
  const search = useApp((s) => s.search);
  const { setLibView, setSort, setSearch, goImport } = useApp.getState();
  return (
    <div
      data-component="TopBar"
      className="flex h-top-bar flex-none items-center gap-4 border-b border-line-subtle px-6"
    >
      <div className="font-mono text-[11px] leading-none font-semibold tracking-[.16em] text-fg">LIBRARY</div>
      <Segmented options={VIEWS} value={libView} onChange={setLibView} aria-label="Library view" />
      <div className="flex items-center gap-2 text-small text-fg-muted">
        <span>Sort</span>
        <Select value={sort} onChange={(e) => setSort(e.target.value as SortKey)} aria-label="Sort">
          <option value="shot">Shot date</option>
          <option value="scan">Scan date</option>
          <option value="stock">Stock</option>
          <option value="name">Name</option>
        </Select>
      </div>
      <input
        id={IDS.librarySearch}
        value={search}
        onChange={(e) => setSearch(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter' || e.key === 'Escape' || e.key === 'ArrowDown') {
            e.preventDefault();
            e.currentTarget.blur();
          }
        }}
        placeholder="Search rolls, stocks, cameras   /"
        className="h-7 w-[280px] rounded-control border border-line bg-field px-2.5 text-[12.5px] text-fg outline-none focus:border-accent"
      />
      <div className="flex-1" />
      <span className="font-mono text-small text-fg-muted tabular-nums">{count}</span>
      <Button variant="primary" className="px-3.5" onClick={() => goImport()}>
        Import
        <ButtonKey>Ctrl I</ButtonKey>
      </Button>
    </div>
  );
}
