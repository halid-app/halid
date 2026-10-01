import { cva } from 'class-variance-authority';
import type { FrameState } from '../../domain/types';
import { cn } from '../../lib/cn';

const stateBadge = cva(
  'inline-flex h-4 flex-none items-center rounded-badge border px-[5px] font-mono text-badge leading-none tracking-[.08em]',
  {
    variants: {
      state: {
        AUTO: 'border-state-auto-border bg-state-auto-bg text-state-auto-fg',
        CORRECTED: 'border-state-corrected-border bg-state-corrected-bg text-state-corrected-fg',
        ACCEPTED: 'border-state-accepted-border bg-state-accepted-bg text-state-accepted-fg',
        SKIPPED: 'border-dashed border-state-skipped-border bg-state-skipped-bg text-state-skipped-fg line-through',
      },
    },
  },
);

/** A frame state, always written out as text (hard rule 4). */
export function StateBadge({ state, className }: { state: FrameState; className?: string }) {
  return (
    <span data-component="StateBadge" className={cn(stateBadge({ state }), className)}>
      {state}
    </span>
  );
}
