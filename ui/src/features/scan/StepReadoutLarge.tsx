import type { FilmType, LabControl, LabCorrection } from '../../backend/contract.gen';
import { isInactive, signed, STEP_EFFECTS, STEP_GROUPS, STEP_NAMES, turnedRound } from '../../domain/steps';
import { cn } from '../../lib/cn';
import { Button, StepKey } from '../../ui';

interface StepsProps {
  film: FilmType;
  steps: LabCorrection;
  /** The key that steps `k` up or down: in its button's tooltip, and on the button as `capOf` writes it. */
  keyOf: (k: LabControl, direction: 1 | -1) => string;
  capOf?: (key: string) => string;
  onStep: (k: LabControl, direction: 1 | -1) => void;
  /** The sign conventions: + lightens, + takes the colour out. */
  invert: { density: boolean; color: boolean };
}

function StepColumn({
  k,
  film,
  value,
  keyOf,
  capOf = (key) => key,
  onStep,
  invert,
}: Omit<StepsProps, 'steps'> & {
  k: LabControl;
  value: number;
}) {
  const off = isInactive(film, k);
  const flipped = turnedRound(k, invert);
  const key = (up: boolean, more: boolean) => {
    const keyText = keyOf(k, up ? 1 : -1);
    return (
      <StepKey
        k={k}
        up={up}
        more={more}
        off={off}
        cap={capOf(keyText)}
        title={`${STEP_NAMES[k]} ${up ? '+' : '−'} (${keyText}) · ${STEP_EFFECTS[k][more ? 0 : 1]}`}
        onClick={() => onStep(k, up ? 1 : -1)}
      />
    );
  };
  return (
    <div data-component="StepColumn" className="flex min-w-0 flex-col items-center gap-0.75">
      <span className={cn('text-meta whitespace-nowrap', off ? 'text-fg-disabled' : 'text-fg-secondary')}>
        {STEP_NAMES[k]}
      </span>
      {key(true, !flipped)}
      <span
        className={cn(
          'py-px font-mono text-[length:var(--spacing-step-value)] leading-none font-medium tabular-nums',
          off ? 'text-inactive' : value ? 'text-accent' : 'text-fg',
        )}
      >
        {signed(value)}
      </span>
      {key(false, flipped)}
    </div>
  );
}

const panel = 'flex min-w-0 flex-col gap-1.25 rounded-control border border-line-card px-2 pt-1.5 pb-2';
const heading = 'font-mono text-badge font-semibold tracking-[.12em] text-fg-muted';
const columns = 'grid min-w-0 grid-cols-[repeat(3,minmax(0,1fr))] gap-2';

interface StepReadoutLargeProps extends StepsProps {
  onPickNeutral: () => void;
  onResetColour: () => void;
}

/** Edit's Lab tab: TONE (D, K, S) and COLOUR (C, M, Y) in two panels, as the keys sit. */
export function StepReadoutLarge({ onPickNeutral, onResetColour, ...props }: StepReadoutLargeProps) {
  const bw = props.film === 'bw';
  const column = (k: LabControl) => <StepColumn key={k} k={k} value={props.steps[k]} {...props} />;
  return (
    <div data-component="StepReadoutLarge" className="flex min-w-0 flex-col gap-2">
      <div className={panel}>
        <span className={heading}>TONE</span>
        <div className={columns}>{STEP_GROUPS.tone.map(column)}</div>
      </div>
      <div className={panel}>
        <div className="flex min-w-0 items-center gap-2">
          <span className={heading}>COLOUR</span>
          <span className="flex-1" />
          <div className="flex gap-1">
            <Button size="20" disabled={bw} title="Sets C M Y from a grey patch" onClick={onPickNeutral}>
              Pick neutral…
            </Button>
            <Button size="20" disabled={bw} title="C M Y back to 0" onClick={onResetColour}>
              Reset colour
            </Button>
          </div>
        </div>
        <div className={columns}>{STEP_GROUPS.colour.map(column)}</div>
      </div>
    </div>
  );
}
