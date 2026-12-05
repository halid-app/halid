import { forwardRef, type ComponentProps } from 'react';
import { cn } from '../lib/cn';
import { useDense } from './Form';

const base = 'rounded-control border border-line bg-field text-fg outline-none focus:border-accent';

export const TextField = forwardRef<HTMLInputElement, ComponentProps<'input'> & { mono?: boolean }>(function TextField(
  { className, mono, ...props },
  ref,
) {
  const dense = useDense();
  return (
    <input
      ref={ref}
      className={cn(
        base,
        dense ? 'h-6.5 px-2 text-small' : cn('h-8 px-2.5', mono ? 'text-control' : 'text-body'),
        mono && 'font-mono',
        className,
      )}
      {...props}
    />
  );
});

export function TextArea({ className, ...props }: ComponentProps<'textarea'>) {
  const dense = useDense();
  return (
    <textarea
      className={cn(
        base,
        'resize-y leading-normal',
        dense ? 'px-2 py-1 text-small' : 'px-2.5 py-2 text-body',
        className,
      )}
      {...props}
    />
  );
}

export function Select({ className, ...props }: ComponentProps<'select'>) {
  return (
    <select
      className={cn(base, 'h-6.5 px-1.5 text-small focus:border-line focus-visible:focus-ring', className)}
      {...props}
    />
  );
}
