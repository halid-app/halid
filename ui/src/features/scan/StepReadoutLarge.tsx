import type { FilmType, LabControl, LabCorrection } from '../../backend/contract.gen';
import { isInactive, signed, STEP_EFFECTS, STEP_GROUPS, STEP_NAMES, turnedRound } from '../../domain/steps';
import { cn } from '../../lib/cn';
import { Button, ButtonKey, StepKey } from '../../ui';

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

const panel = 'relative flex min-w-0 flex-col gap-1.25 rounded-control border border-line-card px-2 pt-3 pb-2';
/** A panel's heading, set in its top edge. */
const legend =
  'absolute -top-1.5 left-1.5 bg-app px-1 font-mono text-badge leading-3 font-semibold tracking-[.12em] text-fg-muted';
const columns = 'grid min-w-0 grid-cols-[repeat(3,minmax(0,1fr))] gap-2';

interface StepReadoutLargeProps extends StepsProps {
  onPickNeutral: () => void;
  onResetColour: () => void;
  /** Their keys, when they have one. */
  pickNeutralKey: string;
  resetColourKey: string;
}

/** Edit's Lab tab: TONE (D, K, S) and COLOUR (C, M, Y) in two panels, as the keys sit. */
export function StepReadoutLarge({
  onPickNeutral,
  onResetColour,
  pickNeutralKey,
  resetColourKey,
  ...props
}: StepReadoutLargeProps) {
  const bw = props.film === 'bw';
  const column = (k: LabControl) => <StepColumn key={k} k={k} value={props.steps[k]} {...props} />;
  const action = (label: string, key: string, title: string, run: () => void) => (
    <Button size="20" disabled={bw} title={title} onClick={run}>
      {label}
      {key && <ButtonKey>{key}</ButtonKey>}
    </Button>
  );
  return (
    <div data-component="StepReadoutLarge" className="flex min-w-0 flex-col gap-4">
      <div className={panel}>
        <span className={legend}>TONE</span>
        <div className={columns}>{STEP_GROUPS.tone.map(column)}</div>
      </div>
      <div className={panel}>
        <span className={legend}>COLOUR</span>
        {/* Set in the edge too, on the right: the panel's own actions. */}
        <div className="absolute -top-2.5 right-1.5 flex gap-1 bg-app px-1">
          {action('Pick neutral…', pickNeutralKey, 'Sets C M Y from a grey patch', onPickNeutral)}
          {action('Reset colour', resetColourKey, 'C M Y back to 0', onResetColour)}
        </div>
        <div className={columns}>{STEP_GROUPS.colour.map(column)}</div>
      </div>
    </div>
  );
}
