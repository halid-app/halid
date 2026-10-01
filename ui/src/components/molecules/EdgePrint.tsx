import { cn } from '../../lib/cn';

export interface EdgeLabel {
  n: number;
  /** Right-hand text: "12A" on film, or a state on the roll page. */
  right?: string;
  /**
   * Printed centred between the numbers: the Overview's non-zero corrections
   * ("D−2 C+2 Y−2 K+1"), cut off with "…" on narrow frames. When set, even
   * to "", the middle slot is kept so the numbers stay at the edges.
   */
  middle?: string;
  active?: boolean;
}

interface EdgePrintProps {
  labels: EdgeLabel[];
  width: number;
  gap: number;
  /**
   * `thumb`: library and roll-page strips. `review`: larger print, with the
   * active frame marked ▲ + number in the accent and a 2px accent underline.
   */
  variant?: 'thumb' | 'review';
  /** Horizontal padding, matching a strip whose frames row is padded. */
  pad?: number;
  className?: string;
}

/** The numbers printed along the film's edge, below each frame. */
export function EdgePrint({ labels, width, gap, variant = 'thumb', pad = 0, className }: EdgePrintProps) {
  const review = variant === 'review';
  return (
    <div
      data-component="EdgePrint"
      className={cn('flex items-center', review ? 'h-[18px]' : 'h-4', className)}
      style={{ gap, padding: pad ? `0 ${pad}px` : undefined }}
    >
      {labels.map((l) => (
        <div
          key={l.n}
          className={cn(
            'flex flex-none justify-between font-mono font-medium tracking-[.08em] text-edge',
            review ? 'h-3.5 items-center border-b-2 text-[10px]' : 'text-[9px]',
            review && (l.active ? 'border-accent' : 'border-transparent'),
          )}
          style={{ width }}
        >
          <span className={cn(l.active && 'font-semibold text-accent')}>
            {l.active ? '▲ ' : ''}
            {l.n}
          </span>
          {l.middle !== undefined && (
            <span
              data-component="StepReadout"
              className="min-w-0 flex-1 truncate px-2 text-center text-[10px] tracking-[.04em] text-accent tabular-nums"
            >
              {l.middle}
            </span>
          )}
          <span>{l.right ?? `${l.n}A`}</span>
        </div>
      ))}
    </div>
  );
}
