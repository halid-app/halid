import { cva, type VariantProps } from 'class-variance-authority';
import type { ComponentProps } from 'react';
import { cn } from '../lib/cn';

const badge = cva(
  'inline-flex flex-none items-center rounded-badge font-mono font-semibold tracking-[.08em] whitespace-nowrap',
  {
    variants: {
      tone: {
        /** A status that needs attention. */
        alert: 'border border-line-emphasis text-fg',
        /** Something fell back. */
        fallback: 'border border-dashed border-fg text-fg',
        /** Plain information. */
        info: 'border border-line-strong text-fg-secondary',
        solid: 'bg-highlight text-app',
        bright: 'bg-fg text-app',
      },
      size: {
        xs: 'h-3.75 px-1 text-mini leading-3.25',
        sm: 'h-4 px-1.25 text-badge leading-3.5',
        md: 'h-4.5 px-1.5 text-badge leading-4',
        note: 'h-4 px-1.25 text-mini leading-none',
        /** For badges that sit in a text baseline. */
        inline: 'inline px-1.25 py-0.5 text-badge',
      },
    },
    defaultVariants: { tone: 'alert', size: 'sm' },
  },
);

type BadgeProps = ComponentProps<'span'> & VariantProps<typeof badge>;

export function Badge({ tone, size, className, ...props }: BadgeProps) {
  return <span className={cn(badge({ tone, size }), className)} {...props} />;
}
