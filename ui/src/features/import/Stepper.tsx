import { cn } from '../../lib/cn';
import { SelectionMarker } from '../../ui';

interface StepperProps {
  steps: readonly string[];
  current: number;
  onStep: (i: number) => void;
  /** The last step that can be gone to: an earlier one until the import starts, or on a repeat roll's folder step its setup. */
  reach: number;
  /** The last step the page on show holds as well as its own: a repeat roll's folder step holds them up to the setup (FR-IMP-11). */
  holds?: number;
}

/** The step rail, in the page's header: one line of the house's small caps. */
export function Stepper({ steps, current, onStep, reach, holds = current }: StepperProps) {
  const buttons = steps.map((label, i) => {
    // A step that can't be gone to yet doesn't look as if it could.
    const reachable = i <= reach && i !== current;
    return (
      <button
        key={label}
        type="button"
        // Continue and Back have keys: the rail is for the mouse (SPEC FR-KEY-10).
        tabIndex={-1}
        aria-current={i === current ? 'step' : undefined}
        disabled={!reachable && i !== current}
        onClick={() => reachable && onStep(i)}
        className={cn(
          'flex h-7 items-center gap-1 border-0 bg-transparent pr-1 font-mono text-label font-semibold tracking-[.16em] uppercase',
          i >= current && i <= holds ? 'text-fg' : reachable ? 'text-fg-secondary hover:text-fg' : 'text-fg-muted',
        )}
      >
        <SelectionMarker on={i === current} />
        {label}
      </button>
    );
  });
  return (
    <nav data-component="Stepper" aria-label="Import steps" className="flex flex-none items-center gap-3">
      {buttons.slice(0, current)}
      {/* The steps on this page, under one line: they're here, not still to come. */}
      <span
        data-part="on-this-page"
        title={holds > current ? 'All on this page' : undefined}
        className={cn('flex items-center gap-3', holds > current && 'border-b border-line-emphasis')}
      >
        {buttons.slice(current, holds + 1)}
      </span>
      {buttons.slice(holds + 1)}
    </nav>
  );
}
