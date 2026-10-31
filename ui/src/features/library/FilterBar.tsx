import type { ReactNode } from 'react';
import type { FilterValues } from '../../backend/contract.gen';
import { activeFilterCount, FILTER_KEYS, FILTERS, filterOptions, type FilterKey } from '../../domain/library';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { Segmented, Select } from '../../ui';

const NO_VALUES: FilterValues = { stocks: [], cameras: [], years: [] };

/** The lists keep their width whatever is chosen. */
const WIDTH: Partial<Record<FilterKey, string>> = { stock: 'w-44', camera: 'w-40', year: 'w-[76px]' };

const Group = ({ label, children }: { label: string; children: ReactNode }) => (
  <span className="flex items-center gap-2">
    {label}
    {children}
  </span>
);

/**
 * Library filters (40px), on one line that scrolls sideways when it doesn't
 * fit. Clear comes first: greyed out with no filters, else with their count
 * in the accent; it clears the search too. Active filters show in the accent.
 */
export function FilterBar() {
  const filters = useApp((s) => s.query.filters);
  const values = useData((d) => d.view?.values) ?? NO_VALUES;
  const { setFilter, clearFilters } = useApp.getState();
  const n = activeFilterCount(filters);
  /** Choose an option by its text in the control; "" is All. */
  const choose = (key: FilterKey, text: string) =>
    setFilter({ [key]: filterOptions(key, values).find((o) => String(o.value) === text)?.value ?? null });
  return (
    <div
      data-component="FilterBar"
      className="flex h-10 flex-none scrollbar-none items-center gap-[18px] overflow-x-auto border-b border-line-subtle px-6 text-small whitespace-nowrap text-fg-muted"
    >
      <span className="font-mono text-[10px] font-semibold tracking-[.14em]">FILTER</span>
      <button
        type="button"
        onClick={clearFilters}
        disabled={n === 0}
        className={cn(
          'flex h-[22px] flex-none items-center gap-1.5 rounded-control border px-2 text-[11.5px]',
          n ? 'border-line-strong text-fg' : 'border-line-card text-fg-disabled',
        )}
      >
        Clear
        {n > 0 && <span className="font-mono text-[11px] font-medium text-accent">{n}</span>}
      </button>
      {FILTER_KEYS.map((key) => {
        const f: { label: string; control: string; numeric?: boolean } = FILTERS[key];
        const value = String(filters[key] ?? '');
        const options = filterOptions(key, values).map((o) => ({ value: String(o.value), label: o.label }));
        return (
          <Group key={key} label={f.label}>
            {f.control === 'segmented' ? (
              <Segmented
                size="sm"
                options={[{ value: '', label: 'All' }, ...options]}
                value={value}
                onChange={(v) => choose(key, v)}
                accentSelected={(v) => v !== ''}
                aria-label={f.label}
              />
            ) : (
              <Select
                value={value}
                onChange={(e) => choose(key, e.target.value)}
                className={cn(
                  'h-6 px-1 text-[11.5px]',
                  WIDTH[key],
                  f.numeric && 'font-mono',
                  value ? 'text-accent' : 'text-fg',
                )}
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
    </div>
  );
}
