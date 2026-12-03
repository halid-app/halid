import type { FilmType, LabControl, LabCorrection } from '../../backend/contract.gen';
import {
  correctionCommand,
  isInactive,
  signed,
  STEP_EFFECTS,
  STEP_GROUPS,
  STEP_NAMES,
  turnedRound,
} from '../../domain/steps';
import { cn } from '../../lib/cn';
import { Button, ButtonKey, StepKey } from '../../ui';
import { GroupHeading } from '../controls/DetailControls';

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
        control={correctionCommand(k, up ? 1 : -1)}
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

const columns = 'grid min-w-0 grid-cols-[repeat(3,minmax(0,1fr))] gap-2';

interface StepReadoutLargeProps extends StepsProps {
  onPickNeutral: () => void;
  onResetColour: () => void;
  /** Their keys, when they have one. */
  pickNeutralKey: string;
  resetColourKey: string;
}

/** Edit's Lab tab: TONE (D, K, S) and COLOUR (C, M, Y), as the keys sit. */
export function StepReadoutLarge({
  onPickNeutral,
  onResetColour,
  pickNeutralKey,
  resetColourKey,
  ...props
}: StepReadoutLargeProps) {
  const bw = props.film === 'bw';
  const column = (k: LabControl) => <StepColumn key={k} k={k} value={props.steps[k]} {...props} />;
  const action = (id: string, label: string, key: string, title: string, run: () => void) => (
    <Button size="20" disabled={bw} title={title} onClick={run} data-ctl={id} data-key-scope="controls">
      {label}
      {key && <ButtonKey>{key}</ButtonKey>}
    </Button>
  );
  return (
    <div data-component="StepReadoutLarge" className="flex min-w-0 flex-col gap-3">
      <div className="flex min-w-0 flex-col gap-1.25">
        <GroupHeading text="TONE" />
        <div className={columns}>{STEP_GROUPS.tone.map(column)}</div>
      </div>
      <div className="flex min-w-0 flex-col gap-1.25">
        <div className="flex min-w-0 items-center gap-2.5">
          <GroupHeading text="COLOUR" className="flex-1" />
          <div className="flex gap-1">
            {action('pickNeutral', 'Pick neutral…', pickNeutralKey, 'Sets C M Y from a grey patch', onPickNeutral)}
            {action('resetColour', 'Reset colour', resetColourKey, 'C M Y back to 0', onResetColour)}
          </div>
        </div>
        <div className={columns}>{STEP_GROUPS.colour.map(column)}</div>
      </div>
    </div>
  );
}
