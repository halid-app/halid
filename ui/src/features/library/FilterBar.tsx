import type { ReactNode } from 'react';
import { runCommand } from '../../commands';
import {
  activeFilterCount,
  FILTER_KEYS,
  FILTERS,
  filterOptions,
  NO_VALUES,
  type FilterKey,
} from '../../domain/library';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { Segmented, Select } from '../../ui';
import { EdgeFades, useOutOfView } from './EdgeFades';

/** The lists keep their width whatever is chosen. */
const WIDTH: Partial<Record<FilterKey, string>> = { stock: 'w-44', camera: 'w-40', year: 'w-19' };

const Group = ({ label, children }: { label: string; children: ReactNode }) => (
  <span className="flex items-center gap-2">
    {label}
    {children}
  </span>
);

/** One line that scrolls sideways when it doesn't fit, fading at the edge that runs on; Clear clears the search too. */
export function FilterBar() {
  const filters = useApp((s) => s.query.filters);
  const searched = useApp((s) => s.query.search.trim() !== '');
  const values = useData((d) => d.view?.values) ?? NO_VALUES;
  const n = activeFilterCount(filters);
  const [out, watch] = useOutOfView();
  /** Choose an option by its text in the control; "" is All. */
  const choose = (key: FilterKey, text: string) =>
    runCommand('library.filter', {
      [key]: filterOptions(key, values).find((o) => String(o.value) === text)?.value ?? null,
    });
  return (
    <div data-component="FilterBar" className="relative flex-none border-b border-line-subtle">
      <div
        ref={watch}
        className="flex h-10 scrollbar-none items-center gap-4.5 overflow-x-auto px-6 text-small whitespace-nowrap text-fg-tertiary"
      >
        <span className="font-mono text-micro font-semibold tracking-[.14em]">FILTER</span>
        <button
          type="button"
          onClick={() => runCommand('library.clearFilters')}
          disabled={n === 0 && !searched}
          className={cn(
            'flex h-5.5 flex-none items-center gap-1.5 rounded-control border px-2 text-meta',
            n || searched ? 'border-line-strong text-fg' : 'border-line-card text-fg-disabled',
          )}
        >
          Clear
          {n > 0 && <span className="font-mono text-caption font-medium text-accent">{n}</span>}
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
                    'h-6 px-1 text-meta',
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
      <EdgeFades out={out} />
    </div>
  );
}
