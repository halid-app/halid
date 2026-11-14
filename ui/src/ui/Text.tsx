import type { HTMLAttributes } from 'react';
import type { BeforeShows } from '../backend/contract.gen';
import { BEFORE_BADGE } from '../domain/controls';
import { cn } from '../lib/cn';

/** Mono uppercase section label: "ROLL", "SCANS", "FLAT-FIELD FRAME"; a heading where it heads a section. */
export function SectionLabel({
  as: Tag = 'div',
  className,
  ...props
}: HTMLAttributes<HTMLElement> & { as?: 'div' | 'h3' }) {
  return (
    <Tag className={cn('font-mono text-label font-semibold tracking-[.16em] text-fg-muted', className)} {...props} />
  );
}

/**
 * Text the user can select and copy: a full path, an error. The rest of the
 * app selects nothing (index.css, NFR-PLAT-02), so this is the one way back in.
 */
export function CopyableText({ className, ...props }: HTMLAttributes<HTMLSpanElement>) {
  return <span data-component="CopyableText" className={cn('cursor-auto select-text', className)} {...props} />;
}

/** The ▸ that marks the selected row, roll or step. Transparent when not selected. */
export function SelectionMarker({ on, className }: { on: boolean; className?: string }) {
  return (
    <span
      aria-hidden
      className={cn(
        'inline-block w-3 flex-none font-mono text-[11px] font-semibold',
        on ? 'text-accent' : 'text-transparent',
        className,
      )}
    >
      ▸
    </span>
  );
}

/** A 1px vertical rule between header items. */
export function VDivider({ className }: { className?: string }) {
  return <span aria-hidden className={cn('h-[18px] w-px flex-none bg-selected', className)} />;
}

/** The "|" separator in the scan header. */
export const Pipe = () => (
  <span aria-hidden className="text-line-strong">
    |
  </span>
);

/** The label shown while `\` is held: what the before shows. */
export function BeforeBadge({ shows, className }: { shows: BeforeShows; className?: string }) {
  return (
    <div
      className={cn(
        'h-5 border border-line-strong bg-app px-2 font-mono text-[10px] leading-[18px] font-semibold tracking-[.12em] text-fg',
        className,
      )}
    >
      {BEFORE_BADGE[shows]}
    </div>
  );
}

export function ProgressBar({
  value,
  className,
  fill = 'bg-fg-secondary',
}: {
  value: number;
  className?: string;
  fill?: string;
}) {
  return (
    <div className={cn('relative h-[3px] bg-line-card', className)}>
      <div
        className={cn('absolute inset-y-0 left-0', fill)}
        style={{ width: `${Math.max(0, Math.min(100, value * 100))}%` }}
      />
    </div>
  );
}

/** A radio circle with an accent dot when selected. */
export function RadioDot({ on, className }: { on: boolean; className?: string }) {
  return (
    <span
      aria-hidden
      className={cn(
        'flex size-3.5 flex-none items-center justify-center rounded-full border border-line-emphasis',
        className,
      )}
    >
      <span className={cn('size-1.5 rounded-full', on ? 'bg-accent' : 'bg-transparent')} />
    </span>
  );
}
