import type { ReactNode } from 'react';
import type { FilterValues } from '../../backend/contract.gen';
import { activeFilterCount, FILTER_KEYS, FILTERS, filterOptions, type FilterKey } from '../../domain/library';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { Segmented, Select } from '../atoms';

const NO_VALUES: FilterValues = { stocks: [], cameras: [], years: [] };

const Group = ({ label, children }: { label: string; children: ReactNode }) => (
  <span className="flex items-center gap-2">
    {label}
    {children}
  </span>
);

/** Library filters (40px). Active filters show in the accent, with a count and Clear. */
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
      className="flex h-10 flex-none items-center gap-[18px] overflow-x-auto border-b border-line-subtle px-6 text-small whitespace-nowrap text-fg-muted"
    >
      <span className="font-mono text-[10px] font-semibold tracking-[.14em]">FILTER</span>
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
                className={cn('h-6 px-1 text-[11.5px]', f.numeric && 'font-mono', value ? 'text-accent' : 'text-fg')}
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
