import { useCallback, useState } from 'react';
import { cn } from '../../lib/cn';

/** Measured in the commit that draws the row: in an effect, a fast scroll would hit React's limit of 50 nested updates. */
export function useOutOfView() {
  const [out, setOut] = useState({ before: false, after: false });
  const watch = useCallback((row: HTMLElement | null) => {
    if (!row) return;
    const update = () => {
      const before = row.scrollLeft > 0;
      const after = row.scrollLeft + row.clientWidth < row.scrollWidth - 1;
      setOut((o) => (o.before === before && o.after === after ? o : { before, after }));
    };
    update();
    row.addEventListener('scroll', update, { passive: true });
    const resized = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(update);
    resized?.observe(row);
    return () => {
      row.removeEventListener('scroll', update);
      resized?.disconnect();
    };
  }, []);
  return [out, watch] as const;
}

/** What the row sits on, so its edges fade into it. */
const GROUND = { app: 'from-app', selected: 'from-row-selected' } as const;

/** A row that runs on fades out at that edge (FR-LIB-07): inside a `relative` box round it. */
export const EdgeFades = ({
  out,
  on = 'app',
}: {
  out: { before: boolean; after: boolean };
  on?: keyof typeof GROUND;
}) => (
  <>
    {out.before && (
      <div
        aria-hidden
        data-part="before"
        className={cn('pointer-events-none absolute inset-y-0 left-0 w-10 bg-linear-to-r', GROUND[on])}
      />
    )}
    {out.after && (
      <div
        aria-hidden
        data-part="after"
        className={cn('pointer-events-none absolute inset-y-0 right-0 w-16 bg-linear-to-l', GROUND[on])}
      />
    )}
  </>
);
