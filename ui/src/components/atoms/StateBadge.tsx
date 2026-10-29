import { cva } from 'class-variance-authority';
import type { FrameEdit } from '../../backend/contract.gen';
import { stateLabel } from '../../domain/states';
import { keyLabel } from '../../keys/describe';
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

/**
 * A frame state, always written out as text (hard rule 4). A frame the
 * analysis skipped says what it found, BLANK or LEADER (FR-LAB-19).
 */
export function StateBadge({ edit, className }: { edit: Pick<FrameEdit, 'state' | 'skipBy'>; className?: string }) {
  const found = edit.state === 'skipped' && typeof edit.skipBy === 'object';
  return (
    <span
      data-component="StateBadge"
      title={
        found ? `Skipped: nothing on it, the analysis found. ${keyLabel('frame.skip')} brings it back.` : undefined
      }
      className={cn(stateBadge({ state: edit.state }), className)}
    >
      {stateLabel(edit)}
    </span>
  );
}
