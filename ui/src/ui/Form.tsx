import type { ReactNode } from 'react';
import { cn } from '../lib/cn';

/** `top` for a field taller than a line (Notes). */
export const FormLabel = ({ children, top = false }: { children: ReactNode; top?: boolean }) => (
  <label className={top ? 'self-start pt-2 text-control text-fg-tertiary' : 'text-control text-fg-tertiary'}>
    {children}
  </label>
);

/** `stacked`: each label over its field, for a narrow panel. */
export const FormGrid = ({ children, stacked = false }: { children: ReactNode; stacked?: boolean }) => (
  <div
    className={cn(
      'grid',
      stacked
        ? 'grid-cols-1 gap-y-1.5 [&>label:not(:first-child)]:mt-2.5'
        : 'grid-cols-[var(--spacing-form-label)_minmax(0,1fr)] items-center gap-x-4 gap-y-3.5',
    )}
  >
    {children}
  </div>
);
