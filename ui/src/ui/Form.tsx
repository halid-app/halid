import type { ReactNode } from 'react';

/** `top` for a field taller than a line (Notes). */
export const FormLabel = ({ children, top = false }: { children: ReactNode; top?: boolean }) => (
  <label className={top ? 'self-start pt-2 text-control text-fg-tertiary' : 'text-control text-fg-tertiary'}>
    {children}
  </label>
);

export const FormGrid = ({ children }: { children: ReactNode }) => (
  <div className="grid grid-cols-[var(--spacing-form-label)_minmax(0,1fr)] items-center gap-x-4 gap-y-3.5">
    {children}
  </div>
);
