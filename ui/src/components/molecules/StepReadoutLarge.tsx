import type { FilmType, LabControl, LabCorrection } from '../../backend/contract.gen';
import { isInactive, signed, STEP_KEYS, STEP_NAMES } from '../../domain/steps';
import { cn } from '../../lib/cn';
import { keyCap } from '../atoms/KeyCap';

interface StepReadoutLargeProps {
  film: FilmType;
  steps: LabCorrection;
  /** The key that steps `k` up or down, printed on its cap. */
  keyOf: (k: LabControl, direction: 1 | -1) => string;
  onStep: (k: LabControl, direction: 1 | -1) => void;
}

/** Edit deck, Lab tab: the large D/C/M/Y/K readout with its key caps. */
export function StepReadoutLarge({ film, steps, keyOf, onStep }: StepReadoutLargeProps) {
  return (
    <div data-component="StepReadoutLarge" className="flex min-w-0 gap-[clamp(8px,1.4vw,26px)] overflow-hidden">
      {STEP_KEYS.map((k) => {
        const v = steps[k];
        const off = isInactive(film, k);
        const name = STEP_NAMES[k];
        const up = keyOf(k, 1);
        const down = keyOf(k, -1);
        const cap = cn(keyCap({ size: 'deck' }), off ? 'text-cap-inactive' : 'text-cap');
        return (
          <div key={k} className="flex min-w-0 flex-[0_1_64px] flex-col gap-1">
            <div
              className={cn(
                'font-mono text-[10.5px] font-medium tracking-[.08em]',
                off ? 'text-fg-disabled' : 'text-fg-secondary',
              )}
            >
              {k.toUpperCase()} <span className="text-fg-faint">{name.toUpperCase().slice(0, 4)}</span>
            </div>
            <div
              className={cn(
                'font-mono text-[clamp(30px,3.4vw,42px)] leading-none font-medium tracking-[-.02em] tabular-nums',
                off ? 'text-inactive' : v ? 'text-accent' : 'text-fg',
              )}
            >
              {signed(v)}
            </div>
            <div className="flex gap-1 pt-1">
              <button type="button" title={`${name} + (${up})`} onClick={() => onStep(k, 1)} className={cap}>
                {up}
              </button>
              <button type="button" title={`${name} − (${down})`} onClick={() => onStep(k, -1)} className={cap}>
                {down}
              </button>
            </div>
          </div>
        );
      })}
    </div>
  );
}
