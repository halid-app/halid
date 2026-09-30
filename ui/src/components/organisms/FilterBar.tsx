import type { ReactNode } from 'react';
import { activeFilterCount } from '../../domain/rolls';
import type { Filters } from '../../domain/types';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { Segmented, Select } from '../atoms';

const PROCESS = [
  { value: '', label: 'All' },
  { value: 'C-41', label: 'C-41' },
  { value: 'B&W', label: 'B&W' },
] as const;
const FORMAT = [
  { value: '', label: 'All' },
  { value: '35mm', label: '35mm' },
  { value: '120', label: '120' },
] as const;
const STATUS = [
  { value: '', label: 'All' },
  { value: 'progress', label: 'In progress' },
  { value: 'done', label: 'Done' },
  { value: 'offline', label: 'Offline' },
] as const;

const Group = ({ label, children }: { label: string; children: ReactNode }) => (
  <span className="flex items-center gap-2">
    {label}
    {children}
  </span>
);

/** Library filters (40px). Active filters show in the accent, with a count and Clear. */
export function FilterBar() {
  const filters = useApp((s) => s.filters);
  const rolls = useApp((s) => s.rolls);
  const { setFilter, clearFilters } = useApp.getState();
  const cameras = [...new Set(rolls.map((r) => r.camera))].sort();
  const years = [...new Set(rolls.map((r) => r.shotSort.slice(0, 4)))].sort().reverse();
  const n = activeFilterCount(filters);
  const nonEmpty = (v: string) => v !== '';
  const seg = <K extends 'process' | 'format' | 'status'>(
    k: K,
    options: readonly { value: string; label: string }[],
  ) => (
    <Segmented
      size="sm"
      options={options}
      value={filters[k] ?? ''}
      onChange={(v) => setFilter(k, (v || undefined) as Filters[K])}
      accentSelected={nonEmpty}
      aria-label={k}
    />
  );
  return (
    <div
      data-component="FilterBar"
      className="flex h-10 flex-none items-center gap-[18px] overflow-x-auto border-b border-line-subtle px-6 text-small whitespace-nowrap text-fg-muted"
    >
      <span className="font-mono text-[10px] font-semibold tracking-[.14em]">FILTER</span>
      <Group label="Process">{seg('process', PROCESS)}</Group>
      <Group label="Format">{seg('format', FORMAT)}</Group>
      <Group label="Status">{seg('status', STATUS)}</Group>
      <Group label="Camera">
        <Select
          value={filters.camera ?? ''}
          onChange={(e) => setFilter('camera', e.target.value)}
          className={cn('h-6 px-1 text-[11.5px]', filters.camera ? 'text-accent' : 'text-fg')}
          aria-label="Camera"
        >
          <option value="">All</option>
          {cameras.map((c) => (
            <option key={c} value={c}>
              {c}
            </option>
          ))}
        </Select>
      </Group>
      <Group label="Year">
        <Select
          value={filters.year ?? ''}
          onChange={(e) => setFilter('year', e.target.value)}
          className={cn('h-6 px-1 font-mono text-[11.5px]', filters.year ? 'text-accent' : 'text-fg')}
          aria-label="Year"
        >
          <option value="">All</option>
          {years.map((y) => (
            <option key={y} value={y}>
              {y}
            </option>
          ))}
        </Select>
      </Group>
      <div className="flex-1" />
      {n > 0 && (
        <span className="flex items-center gap-2.5">
          <span className="font-mono text-[11.5px] text-accent">
            {n} filter{n > 1 ? 's' : ''}
          </span>
          <button
            type="button"
            onClick={clearFilters}
            className="px-1.5 py-px text-small text-fg-secondary hover:text-fg"
          >
            Clear
          </button>
        </span>
      )}
    </div>
  );
}
