import { forwardRef, type ComponentProps } from 'react';
import { cn } from '../../lib/cn';

const base = 'rounded-control border border-line bg-field text-fg outline-none focus:border-accent';

/** Single-line text input (forms, search). */
export const TextField = forwardRef<HTMLInputElement, ComponentProps<'input'> & { mono?: boolean }>(function TextField(
  { className, mono, ...props },
  ref,
) {
  return (
    <input
      ref={ref}
      className={cn(base, 'h-8 px-2.5', mono ? 'font-mono text-[12.5px]' : 'text-body', className)}
      {...props}
    />
  );
});

export function TextArea({ className, ...props }: ComponentProps<'textarea'>) {
  return <textarea className={cn(base, 'resize-y px-2.5 py-2 text-body leading-normal', className)} {...props} />;
}

/** A choice from a list: its border stays, and keyboard focus shows as the ring. */
export function Select({ className, ...props }: ComponentProps<'select'>) {
  return (
    <select
      className={cn(base, 'h-[26px] px-1.5 text-small focus:border-line focus-visible:focus-ring', className)}
      {...props}
    />
  );
}
