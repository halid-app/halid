import { cva, type VariantProps } from 'class-variance-authority';
import type { ComponentProps } from 'react';
import { cn } from '../lib/cn';

const keyCap = cva(
  'inline-flex flex-none items-center justify-center rounded-control border border-b-2 border-line-strong font-mono text-keycap leading-none font-medium whitespace-nowrap',
  {
    variants: {
      size: {
        /** Beside a readout's label: the key that changes it. */
        xs: 'h-3.5 min-w-3.5 bg-raised px-0.5 text-tag text-cap',
        sm: 'h-keycap min-w-4.5 bg-raised px-1 text-cap',
        md: 'h-5 min-w-5 bg-toast px-1.25 text-fg',
        deck: 'h-5 min-w-6.5 bg-raised px-1 hover:bg-hover',
      },
    },
    defaultVariants: { size: 'sm' },
  },
);

type KeyCapProps = ComponentProps<'span'> & VariantProps<typeof keyCap>;

export function KeyCap({ size, className, ...props }: KeyCapProps) {
  return <span className={cn(keyCap({ size }), className)} {...props} />;
}

/** ⌘ Z / ⌘ ⇧ Z: keys that don't fit wrap whole, each "/" with the key before it. */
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
