import { cva, type VariantProps } from 'class-variance-authority';
import type { ComponentProps } from 'react';
import { cn } from '../../lib/cn';

const keyCap = cva(
  'inline-flex flex-none items-center justify-center rounded-control border border-b-2 border-line-strong font-mono text-[10.5px] leading-none font-medium',
  {
    variants: {
      size: {
        /** Key-hint lines. */
        sm: 'h-keycap min-w-[18px] bg-raised px-1 text-cap',
        /** Shortcut sheet. */
        md: 'h-5 min-w-5 bg-toast px-[5px] text-fg',
        /** Clickable caps under the large readout. */
        deck: 'h-5 min-w-[26px] bg-raised px-1 hover:bg-hover',
      },
    },
    defaultVariants: { size: 'sm' },
  },
);

type KeyCapProps = ComponentProps<'span'> & VariantProps<typeof keyCap>;

/** A key cap glyph, e.g. "Q", "Ctrl", "↵". */
export function KeyCap({ size, className, ...props }: KeyCapProps) {
  return <span className={cn(keyCap({ size }), className)} {...props} />;
}

export { keyCap };
