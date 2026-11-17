import { cva, type VariantProps } from 'class-variance-authority';
import type { ComponentProps } from 'react';
import { cn } from '../lib/cn';

const keyCap = cva(
  'inline-flex flex-none items-center justify-center rounded-control border border-b-2 border-line-strong font-mono text-[10.5px] leading-none font-medium whitespace-nowrap',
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

/**
 * Several keys, each as its caps, with "/" between them: ⌘ Z / ⌘ ⇧ Z. A
 * key's caps stay on one line; keys that don't fit wrap whole, each "/"
 * with the key before it.
 */
export function KeyCaps({ keys, className }: { keys: readonly (readonly string[])[]; className?: string }) {
  return (
    <span className={cn('flex flex-wrap items-center gap-1', className)}>
      {keys.map((caps, i) => (
        <span key={i} data-part="key" className="flex flex-none items-center gap-1">
          {caps.map((k, j) => (
            <KeyCap key={j} size="md">
              {k}
            </KeyCap>
          ))}
          {i < keys.length - 1 && <span className="text-fg-faint">/</span>}
        </span>
      ))}
    </span>
  );
}
