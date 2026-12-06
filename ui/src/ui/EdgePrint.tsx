import { memo, type ReactNode } from 'react';
import { STATE_LABELS } from '../domain/states';
import { cn } from '../lib/cn';

interface EdgeLabelProps {
  n: number;
  width: number;
  /** Right-hand text: "12A" on film, or a state on the roll page; empty, nothing, skipped too (a narrow frame's number alone). */
  right?: string;
  /** The corrections in Overview and Single ("D−2 C+2"), in the edge's own colour, as the accent stays off the film; even "" keeps the numbers at the edges. */
  middle?: string;
  active?: boolean;
  /** One of several frames selected (FR-ROLL-03): underlined, in grey. */
  selected?: boolean;
  review?: boolean;
  /** Its number struck through, as a lab strikes a frame out, and SKIPPED in place of `right`: the picture keeps its brightness. */
  skipped?: boolean;
}

export const EdgeLabel = memo(function EdgeLabel({
  n,
  width,
  right,
  middle,
  active = false,
  selected = false,
  review = false,
  skipped = false,
}: EdgeLabelProps) {
  return (
    <div
      className={cn(
        'flex flex-none justify-between font-mono font-medium tracking-[.08em] text-edge',
        review ? 'h-3.5 items-center border-b-2 text-edge-print' : 'text-mini',
        review && (selected ? 'border-fg-soft' : 'border-transparent'),
      )}
      style={{ width }}
    >
      <span className={cn(active && 'font-semibold text-accent')}>
        {active ? '▲ ' : ''}
        {skipped ? <s>{n}</s> : n}
      </span>
      {middle !== undefined && (
        <span
          data-component="StepReadout"
          className="min-w-0 flex-1 truncate px-2 text-center text-edge-print font-semibold tracking-[.04em] text-edge tabular-nums"
        >
          {middle}
        </span>
      )}
      <span>{skipped && right !== '' ? STATE_LABELS.skipped : (right ?? `${n}A`)}</span>
    </div>
  );
});

interface EdgePrintProps {
  gap: number;
  variant?: 'thumb' | 'review';
  /** Horizontal, matching a strip whose frames row is padded. */
  pad?: number;
  height?: number;
  className?: string;
  /** One `EdgeLabel` per frame. */
  children: ReactNode;
}

export function EdgePrint({ gap, variant = 'thumb', pad = 0, height, className, children }: EdgePrintProps) {
  return (
    <div
      data-component="EdgePrint"
      className={cn('flex items-center', variant === 'review' ? 'h-4.5' : 'h-4', className)}
      style={{ gap, height, padding: pad ? `0 ${pad}px` : undefined }}
    >
      {children}
    </div>
  );
}
