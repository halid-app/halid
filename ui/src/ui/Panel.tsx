import type { HTMLAttributes, ReactNode } from 'react';
import { cn } from '../lib/cn';
import { SectionLabel } from './Text';

/** A group of settings as a machine's panel, its name inside the frame: Preferences' groups, Keys' groups. */
export function Panel({
  title,
  className,
  children,
  ...props
}: Omit<HTMLAttributes<HTMLElement>, 'title'> & { title: ReactNode }) {
  return (
    <section
      className={cn(
        'flex flex-none flex-col gap-2 rounded-control border border-line-card px-3.5 pt-3 pb-3.5',
        className,
      )}
      {...props}
    >
      <SectionLabel as="h3" className="pb-0.5">
        {title}
      </SectionLabel>
      {children}
    </section>
  );
}
