import { cva } from 'class-variance-authority';
import type { Blank, FrameEdit } from '../../backend/contract.gen';
import { stateLabel } from '../../domain/states';
import { keyLabel } from '../../keys/describe';
import { cn } from '../../lib/cn';

const stateBadge = cva(
  'inline-flex h-4 flex-none items-center rounded-badge border px-1.25 font-mono text-badge leading-none tracking-[.08em]',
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

const FOUND = {
  unexposed: 'found nothing on this frame',
  leader: 'found fogged leader on this frame',
} as const satisfies Record<Blank, string>;

/** A frame the analysis skipped says what it found (FR-LAB-19). */
export function stateTip(edit: Pick<FrameEdit, 'state' | 'skipBy'>) {
  const by = edit.state === 'skipped' && typeof edit.skipBy === 'object' ? edit.skipBy.app : null;
  return by ? `The analysis ${FOUND[by]} and skipped it. ${keyLabel('frame.skip')} brings it back.` : undefined;
}

/** Always written out as text. */
export function StateBadge({ edit, className }: { edit: Pick<FrameEdit, 'state' | 'skipBy'>; className?: string }) {
  return (
    <span
      data-component="StateBadge"
      title={stateTip(edit)}
      className={cn(stateBadge({ state: edit.state }), className)}
    >
      {stateLabel(edit)}
    </span>
  );
}
