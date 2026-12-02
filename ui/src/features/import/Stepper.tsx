import { cn } from '../../lib/cn';
import { SelectionMarker } from '../../ui';

interface StepperProps {
  steps: readonly string[];
  current: number;
  /** Earlier steps can be revisited until the import starts. */
  onStep: (i: number) => void;
  canRevisit: boolean;
}

export function Stepper({ steps, current, onStep, canRevisit }: StepperProps) {
  return (
    <div data-component="Stepper" className="flex w-60 flex-none flex-col gap-0.5 border-r border-line-subtle py-6">
      {steps.map((label, i) => {
        // Only an earlier step can be gone back to; a later one isn't reachable yet, and doesn't look it.
        const reachable = canRevisit && i < current;
        return (
          <button
            key={label}
            type="button"
            aria-current={i === current ? 'step' : undefined}
            disabled={!reachable && i !== current}
            onClick={() => reachable && onStep(i)}
            className={cn(
              'flex h-9 items-center gap-3 border-0 px-5 text-left text-body',
              i === current ? 'bg-raised' : 'bg-transparent',
              reachable && 'hover:bg-row-hover',
              i <= current ? 'text-fg' : 'text-fg-tertiary',
            )}
          >
            <SelectionMarker on={i === current} />
            <span className="w-3.5 font-mono text-caption font-medium text-fg-tertiary">{i + 1}</span>
            <span>{label}</span>
            <div className="flex-1" />
            <span className="font-mono text-micro text-fg-muted">{i < current ? 'DONE' : ''}</span>
          </button>
        );
      })}
    </div>
  );
}
