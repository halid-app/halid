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
import { Button, MenuValue } from '../../ui';
import { EdgeFades, useOutOfView } from './EdgeFades';

/** One line of menus, as the header's Sort; it scrolls sideways when it doesn't fit, fading at the edge that runs on. Clear, first so it stays in sight, clears the search too. */
export function FilterBar() {
  const filters = useApp((s) => s.query.filters);
  const searched = useApp((s) => s.query.search.trim() !== '');
  const values = useData((d) => d.view?.values) ?? NO_VALUES;
  const n = activeFilterCount(filters);
  const [out, watch] = useOutOfView();
  /** Choose an option by its text in the menu; "" is All. */
  const choose = (key: FilterKey, text: string) =>
    runCommand('library.filter', {
      [key]: filterOptions(key, values).find((o) => String(o.value) === text)?.value ?? null,
    });
  return (
    <div data-component="FilterBar" className="relative flex-none border-b border-line-subtle">
      <div
        ref={watch}
        className="flex h-10 scrollbar-none items-center gap-6 overflow-x-auto px-6 text-small whitespace-nowrap text-fg-tertiary"
      >
        <span className="font-mono text-micro font-semibold tracking-[.14em]">FILTER</span>
        <Button
          size="24"
          variant="ghost"
          onClick={() => runCommand('library.clearFilters')}
          disabled={n === 0 && !searched}
        >
          Clear
          {n > 0 && <span className="font-mono text-caption font-medium text-accent">{n}</span>}
        </Button>
        {FILTER_KEYS.map((key) => {
          const { label, numeric }: { label: string; numeric?: boolean } = FILTERS[key];
          const value = String(filters[key] ?? '');
          const options = filterOptions(key, values).map((o) => ({ value: String(o.value), label: o.label }));
          return (
            <span key={key} className="flex items-center gap-2">
              {label}
              <MenuValue
                label={label}
                value={value}
                options={[{ value: '', label: 'All' }, ...options]}
                onChange={(v) => choose(key, v)}
                className={cn(numeric && 'font-mono', value && 'text-accent')}
              />
            </span>
          );
        })}
      </div>
      <EdgeFades out={out} />
    </div>
  );
}
