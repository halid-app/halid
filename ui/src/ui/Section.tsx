import type { HTMLAttributes, ReactNode } from 'react';
import { cn } from '../lib/cn';
import { SectionLabel } from './Text';

/** A group of settings under its heading, a hairline under that: Preferences' groups, Keys' groups. */
export function Section({
  title,
  className,
  children,
  ...props
}: Omit<HTMLAttributes<HTMLElement>, 'title'> & { title: ReactNode }) {
  return (
    <section className={cn('flex flex-none flex-col', className)} {...props}>
      <SectionLabel as="h3" className="border-b border-line-sheet pb-1">
        {title}
      </SectionLabel>
      {children}
    </section>
  );
}
