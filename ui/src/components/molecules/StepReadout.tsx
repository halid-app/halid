import { readout, type ReadoutPart } from '../../domain/steps';
import type { Roll, Steps } from '../../domain/types';
import { cn } from '../../lib/cn';

/** Accent for non-default values, grey for zero, disabled for inactive B&W channels. */
export const partColour = (p: ReadoutPart) =>
  p.inactive ? 'text-fg-disabled' : p.zero ? 'text-step-zero' : 'text-accent';

interface StepReadoutProps {
  roll: Pick<Roll, 'bw'>;
  steps: Steps;
  className?: string;
}

/** All five steps, "D+2 C0 M−1 Y0 K0", each coloured by its value (Edit tab row). */
export function StepReadout({ roll, steps, className }: StepReadoutProps) {
  return (
    <span
      data-component="StepReadout"
      className={cn(
        'flex flex-wrap gap-x-1.5 gap-y-0.5 font-mono text-[11px] font-medium whitespace-nowrap tabular-nums',
        className,
      )}
    >
      {readout(roll, steps).map((p) => (
        <span key={p.key} className={partColour(p)}>
          {p.label}
          {p.value}
        </span>
      ))}
    </span>
  );
}
