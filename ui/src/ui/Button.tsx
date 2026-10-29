import { cva, type VariantProps } from 'class-variance-authority';
import type { ComponentProps } from 'react';
import { cn } from '../lib/cn';

const button = cva('inline-flex flex-none items-center justify-center gap-2 rounded-control border whitespace-nowrap', {
  variants: {
    variant: {
      /** Orange: the one primary action on a surface. */
      primary: 'border-0 bg-accent font-semibold text-accent-ink',
      outline: 'border-line-strong bg-transparent text-fg hover:bg-press',
      /** Outline for secondary, rarely used actions. */
      quiet: 'border-line-strong bg-transparent text-fg-secondary hover:bg-press hover:text-fg',
      /** A confirmed destructive action in a dialog: never orange. */
      confirm: 'border-line-emphasis bg-press text-fg',
      ghost: 'border-0 bg-transparent text-fg-secondary hover:text-fg',
      /** Words only, quieter than ghost: a sheet's Close, a field's Clear. */
      text: 'border-0 bg-transparent text-fg-tertiary hover:text-fg',
    },
    /** The height, in pixels. */
    size: {
      '20': 'h-5 px-[7px] text-[11px]',
      '22': 'h-[22px] px-2.5 text-[11.5px]',
      '24': 'h-6 px-2.5 text-small',
      '26': 'h-[26px] px-3 text-small',
      '28': 'h-7 px-3 text-[12.5px]',
      '30': 'h-[30px] px-3.5 text-[12.5px]',
      '32': 'h-8 px-4 text-[12.5px]',
      /** As tall as its words, for a button that sits in a line of text. */
      inline: 'px-1.5 py-px text-small',
    },
  },
  defaultVariants: { variant: 'outline', size: '28' },
});

export type ButtonProps = ComponentProps<'button'> & VariantProps<typeof button>;

export function Button({ variant, size, className, type = 'button', ...props }: ButtonProps) {
  return <button type={type} className={cn(button({ variant, size }), className)} {...props} />;
}

/** A key hint printed inside a button, e.g. "Import  Ctrl I". */
export function ButtonKey({ children, className }: { children: string; className?: string }) {
  return <span className={cn('font-mono text-[10.5px] font-medium opacity-70', className)}>{children}</span>;
}
