import type { ReactNode } from 'react';

/** A field's label in a FormGrid; `top` for a field taller than a line (Notes). */
export const FormLabel = ({ children, top = false }: { children: ReactNode; top?: boolean }) => (
  <label className={top ? 'self-start pt-2 text-[12.5px] text-fg-tertiary' : 'text-[12.5px] text-fg-tertiary'}>
    {children}
  </label>
);

/** The label/field grid shared by the roll page and import. */
export const FormGrid = ({ children }: { children: ReactNode }) => (
  <div className="grid grid-cols-[96px_minmax(0,1fr)] items-center gap-x-4 gap-y-3.5">{children}</div>
);
