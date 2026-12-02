import { cn } from '../../lib/cn';
import { SelectionMarker } from '../../ui';

interface StepperProps {
  steps: readonly string[];
  current: number;
  onStep: (i: number) => void;
  /** The last step that can be gone to: an earlier one until the import starts, or on a repeat roll's folder step its setup. */
  reach: number;
}

export function Stepper({ steps, current, onStep, reach }: StepperProps) {
  return (
    <div data-component="Stepper" className="flex w-60 flex-none flex-col gap-0.5 border-r border-line-subtle py-6">
      {steps.map((label, i) => {
        // A step that can't be gone to yet doesn't look as if it could.
        const reachable = i <= reach && i !== current;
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
              i <= current || reachable ? 'text-fg' : 'text-fg-tertiary',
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
