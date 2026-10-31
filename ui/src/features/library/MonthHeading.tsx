import type { CSSProperties } from 'react';
import type { Month } from '../../domain/months';
import { cn } from '../../lib/cn';

/** "AUG 2026 · 3 ROLLS" over a month's rolls (FR-LIB-14). */
export function MonthHeading({ month, className, style }: { month: Month; className?: string; style?: CSSProperties }) {
  return (
    <div
      data-component="MonthHeading"
      style={style}
      className={cn(
        'flex h-full items-center gap-3 font-mono text-[10px] font-semibold tracking-[.14em] text-fg-muted uppercase',
        className,
      )}
    >
      <span>
        {month.label} · {month.count} {month.count === 1 ? 'roll' : 'rolls'}
      </span>
      <div className="h-px flex-1 bg-line-subtle" />
    </div>
  );
}
