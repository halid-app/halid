import { cva, type VariantProps } from 'class-variance-authority';
import type { ComponentProps } from 'react';
import { cn } from '../lib/cn';

const badge = cva(
  'inline-flex flex-none items-center rounded-badge font-mono font-semibold tracking-[.08em] whitespace-nowrap',
  {
    variants: {
      tone: {
        /** OFFLINE, NO FLAT-FIELD: a status that needs attention. */
        alert: 'border border-line-emphasis text-fg',
        /** CPU PREVIEW: something fell back. */
        fallback: 'border border-dashed border-fg text-fg',
        /** FLAT-FIELD, NOT SUPPORTED YET: plain information. */
        info: 'border border-line-strong text-fg-secondary',
        /** PICK, NOT ACCEPTED: a light fill. */
        solid: 'bg-highlight text-app',
        bright: 'bg-fg text-app',
      },
      size: {
        xs: 'h-[15px] px-1 text-[9px] leading-[13px]',
        sm: 'h-4 px-[5px] text-badge leading-[14px]',
        md: 'h-[18px] px-1.5 text-badge leading-4',
        /** A frame's notes in words, beside its state: CHECK CROP, RAW MISSING. */
        note: 'h-4 px-[5px] text-[9px] leading-none',
        /** Padding-sized, for badges that sit in a text baseline. */
        inline: 'inline px-[5px] py-0.5 text-badge',
      },
    },
    defaultVariants: { tone: 'alert', size: 'sm' },
  },
);

type BadgeProps = ComponentProps<'span'> & VariantProps<typeof badge>;

export function Badge({ tone, size, className, ...props }: BadgeProps) {
  return <span className={cn(badge({ tone, size }), className)} {...props} />;
}
