import { createContext, useContext, type ReactNode } from 'react';
import { cn } from '../lib/cn';

const Dense = createContext(false);

/** Inside a dense form, a field takes the deck's size: 26 px high, 12 px text. */
export const useDense = () => useContext(Dense);

/** `top` for a field taller than a line (Notes). */
export const FormLabel = ({ children, top = false }: { children: ReactNode; top?: boolean }) => {
  const dense = useDense();
  return (
    <label
      className={cn(
        'text-fg-tertiary',
        dense ? 'text-small' : 'text-control',
        top && (dense ? 'self-start pt-1.5' : 'self-start pt-2'),
      )}
    >
      {children}
    </label>
  );
};

/** `stacked`: each label over its field, for a narrow panel. `dense`: the deck's rhythm, to sit under a deck of controls. */
export const FormGrid = ({
  children,
  stacked = false,
  dense = false,
}: {
  children: ReactNode;
  stacked?: boolean;
  dense?: boolean;
}) => (
  <Dense.Provider value={dense}>
    <div
      className={cn(
        'grid',
        stacked
          ? 'grid-cols-1 gap-y-1.5 [&>label:not(:first-child)]:mt-2.5'
          : 'grid-cols-[var(--spacing-form-label)_minmax(0,1fr)] items-center',
        !stacked && (dense ? 'gap-x-2.5 gap-y-2' : 'gap-x-4 gap-y-3.5'),
      )}
    >
      {children}
    </div>
  </Dense.Provider>
);
