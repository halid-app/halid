import { memo, type ReactNode } from 'react';
import { cn } from '../lib/cn';

interface EdgeLabelProps {
  /** The frame number. */
  n: number;
  width: number;
  /** Right-hand text: "12A" on film, or a state on the roll page. */
  right?: string;
  /**
   * Printed centred between the numbers: the Overview's non-zero corrections
   * ("D−2 C+2 Y−2 K+1"), cut off with "…" on narrow frames. When set, even
   * to "", the middle slot is kept so the numbers stay at the edges.
   */
  middle?: string;
  active?: boolean;
  /** One of several frames selected (FR-ROLL-03): underlined too, not in the accent. */
  selected?: boolean;
  review?: boolean;
}

/** One frame's print along the film edge. */
export const EdgeLabel = memo(function EdgeLabel({
  n,
  width,
  right,
  middle,
  active = false,
  selected = false,
  review = false,
}: EdgeLabelProps) {
  return (
    <div
      className={cn(
        'flex flex-none justify-between font-mono font-medium tracking-[.08em] text-edge',
        review ? 'h-3.5 items-center border-b-2 text-edge-print' : 'text-mini',
        review && (active ? 'border-accent' : selected ? 'border-fg-soft' : 'border-transparent'),
      )}
      style={{ width }}
    >
      <span className={cn(active && 'font-semibold text-accent')}>
        {active ? '▲ ' : ''}
        {n}
      </span>
      {middle !== undefined && (
        <span
          data-component="StepReadout"
          className="min-w-0 flex-1 truncate px-2 text-center text-edge-print tracking-[.04em] text-accent tabular-nums"
        >
          {middle}
        </span>
      )}
      <span>{right ?? `${n}A`}</span>
    </div>
  );
});

interface EdgePrintProps {
  gap: number;
  /**
   * `thumb`: library and roll-page strips. `review`: larger print, with the
   * active frame marked ▲ + number in the accent and a 2px accent underline.
   */
  variant?: 'thumb' | 'review';
  /** Horizontal padding, matching a strip whose frames row is padded. */
  pad?: number;
  /** In place of the variant's own: where a layout sets it. */
  height?: number;
  className?: string;
  /** One `EdgeLabel` per frame. */
  children: ReactNode;
}

/** The numbers printed along the film's edge, below each frame. */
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
