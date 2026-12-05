import type { HTMLAttributes } from 'react';
import type { BeforeShows } from '../backend/contract.gen';
import { BEFORE_BADGE } from '../domain/controls';
import { cn } from '../lib/cn';

/** The small caps label (SPEC §10), in its one spelling: over a readout's value, heading a section, naming what's beside it. */
export function CapsLabel({
  as: Tag = 'div',
  className,
  ...props
}: HTMLAttributes<HTMLElement> & { as?: 'div' | 'span' | 'h3' | 'h4' }) {
  return <Tag className={cn('font-mono text-label text-fg-muted uppercase', className)} {...props} />;
}

/** The rest of the app selects nothing (NFR-PLAT-02): this is the one way back in. */
export function CopyableText({ className, ...props }: HTMLAttributes<HTMLSpanElement>) {
  return <span data-component="CopyableText" className={cn('cursor-auto select-text', className)} {...props} />;
}

export function SelectionMarker({ on, className }: { on: boolean; className?: string }) {
  return (
    <span
      aria-hidden
      className={cn(
        'inline-block w-3 flex-none font-mono text-caption font-semibold',
        on ? 'text-accent' : 'text-transparent',
        className,
      )}
    >
      ▸
    </span>
  );
}

/** A header's note (NO FLAT-FIELD, OFFLINE): plain caps, no box. */
export function Note({ className, ...props }: HTMLAttributes<HTMLSpanElement>) {
  return (
    <span
      className={cn('flex-none font-mono text-badge font-semibold tracking-[.08em] text-fg', className)}
      {...props}
    />
  );
}

/** Shown while `\` is held. */
export function BeforeBadge({ shows, className }: { shows: BeforeShows; className?: string }) {
  return (
    <div
      className={cn('h-5 border border-line-strong bg-app px-2 font-mono text-label leading-4.5 text-fg', className)}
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
    <div className={cn('relative h-0.75 bg-line-card', className)}>
      <div
        className={cn('absolute inset-y-0 left-0', fill)}
        style={{ width: `${Math.max(0, Math.min(100, value * 100))}%` }}
      />
    </div>
  );
}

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
