import { cva, type VariantProps } from 'class-variance-authority';
import type { ComponentProps } from 'react';
import { cn } from '../lib/cn';

// Disabled, every variant greys out the same way; a primary drops the accent, which means "the action to take".
const button = cva(
  'inline-flex flex-none items-center justify-center gap-2 rounded-control border whitespace-nowrap disabled:text-fg-disabled',
  {
    variants: {
      variant: {
        /** The one primary action on a surface. */
        primary: 'border-0 bg-accent font-semibold text-accent-ink disabled:bg-press',
        outline: 'border-line-strong bg-transparent text-fg enabled:hover:bg-press disabled:border-line-card',
        /** Secondary, rarely used actions. */
        quiet:
          'border-line-strong bg-transparent text-fg-secondary enabled:hover:bg-press enabled:hover:text-fg disabled:border-line-card',
        /** A confirmed destructive action in a dialog: never orange. */
        confirm: 'border-line-emphasis bg-press text-fg disabled:border-line-card disabled:bg-transparent',
        ghost: 'border-0 bg-transparent text-fg-secondary enabled:hover:text-fg',
        text: 'border-0 bg-transparent text-fg-tertiary enabled:hover:text-fg',
      },
      size: {
        '20': 'h-5 px-1.75 text-caption',
        '22': 'h-5.5 px-2.5 text-meta',
        '24': 'h-6 px-2.5 text-small',
        '26': 'h-6.5 px-3 text-small',
        '28': 'h-7 px-3 text-control',
        '30': 'h-7.5 px-3.5 text-control',
        '32': 'h-8 px-4 text-control',
        inline: 'px-1.5 py-px text-small',
      },
    },
    defaultVariants: { variant: 'outline', size: '28' },
  },
);

export type ButtonProps = ComponentProps<'button'> & VariantProps<typeof button>;

export function Button({ variant, size, className, type = 'button', ...props }: ButtonProps) {
  return <button type={type} className={cn(button({ variant, size }), className)} {...props} />;
}

/** A button's key: set apart by its face, in the button's own colour, which every variant keeps readable. */
export function ButtonKey({ children, className }: { children: string; className?: string }) {
  return <span className={cn('font-mono text-keycap font-medium', className)}>{children}</span>;
}
