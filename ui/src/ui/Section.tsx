import type { HTMLAttributes, ReactNode } from 'react';
import type { Keyed } from '../keys/describe';
import { cn } from '../lib/cn';
import { KeyText } from './KeyText';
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

/** A group's heading, a rule after it: Edit's groups, the roll page's sections. What follows the name (a PICK badge) sits before the rule. */
export function GroupHeading({
  text,
  all = false,
  className,
  children,
}: {
  text: string | Keyed;
  all?: boolean;
  className?: string;
  children?: ReactNode;
}) {
  return (
    <div
      data-component="ControlGroup"
      className={cn(
        'flex min-w-0 flex-none items-center gap-2.5 font-mono text-badge font-semibold tracking-[.12em]',
        all ? 'text-scope-tag' : 'text-fg-muted',
        className,
      )}
    >
      <span className="whitespace-nowrap">
        <KeyText text={text} />
      </span>
      {children}
      <span className="h-px flex-1 bg-line-subtle" />
    </div>
  );
}
