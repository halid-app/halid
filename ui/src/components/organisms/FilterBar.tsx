import type { ReactNode } from 'react';
import { activeFilterCount, FACETS, type FacetKey } from '../../domain/library';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { Segmented, Select } from '../atoms';

/** How each filter is drawn. The filters themselves are in domain/library.ts. */
const LOOK: Record<FacetKey, { control: 'segmented' } | { control: 'select'; numeric?: boolean }> = {
  process: { control: 'segmented' },
  format: { control: 'segmented' },
  status: { control: 'segmented' },
  stock: { control: 'select' },
  camera: { control: 'select' },
  year: { control: 'select', numeric: true },
};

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
  const n = activeFilterCount(filters);
  return (
    <div
      data-component="FilterBar"
      className="flex h-10 flex-none items-center gap-[18px] overflow-x-auto border-b border-line-subtle px-6 text-small whitespace-nowrap text-fg-muted"
    >
      <span className="font-mono text-[10px] font-semibold tracking-[.14em]">FILTER</span>
      {FACETS.map((f) => {
        const value = filters[f.key] ?? '';
        const options = f.options(rolls).map((o) => ({ value: o.value, label: o.label }));
        const look = LOOK[f.key];
        return (
          <Group key={f.key} label={f.label}>
            {look.control === 'segmented' ? (
              <Segmented
                size="sm"
                options={[{ value: '', label: 'All' }, ...options]}
                value={value}
                onChange={(v) => setFilter(f.key, v)}
                accentSelected={(v) => v !== ''}
                aria-label={f.label}
              />
            ) : (
              <Select
                value={value}
                onChange={(e) => setFilter(f.key, e.target.value)}
                className={cn('h-6 px-1 text-[11.5px]', look.numeric && 'font-mono', value ? 'text-accent' : 'text-fg')}
                aria-label={f.label}
              >
                <option value="">All</option>
                {options.map((o) => (
                  <option key={o.value} value={o.value}>
                    {o.label}
                  </option>
                ))}
              </Select>
            )}
          </Group>
        );
      })}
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
