import { cva } from 'class-variance-authority';
import type { FrameState } from '../../backend/contract.gen';
import { STATE_LABELS } from '../../domain/states';
import { cn } from '../../lib/cn';

const stateBadge = cva(
  'inline-flex h-4 flex-none items-center rounded-badge border px-[5px] font-mono text-badge leading-none tracking-[.08em]',
  {
    variants: {
      state: {
        auto: 'border-state-auto-border bg-state-auto-bg text-state-auto-fg',
        corrected: 'border-state-corrected-border bg-state-corrected-bg text-state-corrected-fg',
        accepted: 'border-state-accepted-border bg-state-accepted-bg text-state-accepted-fg',
        skipped: 'border-dashed border-state-skipped-border bg-state-skipped-bg text-state-skipped-fg line-through',
      },
    },
  },
);

/** A frame state, always written out as text (hard rule 4). */
export function StateBadge({ state, className }: { state: FrameState; className?: string }) {
  return (
    <span data-component="StateBadge" className={cn(stateBadge({ state }), className)}>
      {STATE_LABELS[state]}
    </span>
  );
}
