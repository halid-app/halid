import type { FilmType, LabControl, LabCorrection } from '../../backend/contract.gen';
import { isInactive, signed, STEP_GROUPS, STEP_NAMES } from '../../domain/steps';
import { cn } from '../../lib/cn';
import { ColourHint } from './ColourHint';

/** What + and − do to the picture, in the default sign convention (FR-LAB-05). */
const EFFECT = {
  d: ['darker', 'lighter'],
  k: ['more contrast', 'less contrast'],
  s: ['more saturated', 'less saturated'],
  c: ['more cyan', 'more red'],
  m: ['more magenta', 'more green'],
  y: ['more yellow', 'more blue'],
} as const satisfies Record<LabControl, readonly [string, string]>;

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

function StepButton({
  k,
  up,
  off,
  keyText,
  cap,
  more,
  onClick,
}: {
  k: LabControl;
  up: boolean;
  off: boolean;
  keyText: string;
  cap: string;
  more: boolean;
  onClick: () => void;
}) {
  const effect = EFFECT[k][more ? 0 : 1];
  return (
    <button
      type="button"
      title={`${STEP_NAMES[k]} ${up ? '+' : '−'} (${keyText}) · ${effect}`}
      onClick={onClick}
      className={cn(
        'flex h-step-button w-full max-w-[76px] items-center justify-center gap-1.5 rounded-control border border-b-2 border-line-strong bg-raised hover:border-fg-faint hover:bg-hover active:translate-y-px active:border-b',
        off ? 'text-cap-inactive' : 'text-cap',
      )}
    >
      <ColourHint k={k} more={more} hidden={off} />
      <span className="font-mono text-[13px] leading-none font-semibold">{up ? '+' : '−'}</span>
      <span className="font-mono text-[10px] leading-none font-medium text-fg-muted">{cap}</span>
    </button>
  );
}

/** One step: its name, + and − buttons with their keys, and its value between them. */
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
  // With the convention turned round, + does the other thing.
  const flipped = k === 'd' ? invert.density : k === 'c' || k === 'm' || k === 'y' ? invert.color : false;
  return (
    <div data-component="StepColumn" className="flex min-w-0 flex-col items-center gap-[3px]">
      <span className={cn('text-[11.5px] whitespace-nowrap', off ? 'text-fg-disabled' : 'text-fg-secondary')}>
        {STEP_NAMES[k]}
      </span>
      <StepButton
        k={k}
        up
        off={off}
        keyText={keyOf(k, 1)}
        cap={capOf(keyOf(k, 1))}
        more={!flipped}
        onClick={() => onStep(k, 1)}
      />
      <span
        className={cn(
          'py-px font-mono text-[length:var(--spacing-step-value)] leading-none font-medium tabular-nums',
          off ? 'text-inactive' : value ? 'text-accent' : 'text-fg',
        )}
      >
        {signed(value)}
      </span>
      <StepButton
        k={k}
        up={false}
        off={off}
        keyText={keyOf(k, -1)}
        cap={capOf(keyOf(k, -1))}
        more={flipped}
        onClick={() => onStep(k, -1)}
      />
    </div>
  );
}

const panel = 'flex min-w-0 flex-col gap-[5px] rounded-control border border-line-card px-2 pt-1.5 pb-2';
const heading = 'font-mono text-[9.5px] font-semibold tracking-[.12em] text-fg-muted';
const columns = 'grid min-w-0 grid-cols-[repeat(3,minmax(0,1fr))] gap-2';
const small =
  'h-5 rounded-control border border-line-strong bg-transparent px-[7px] text-[11px] text-fg hover:bg-press disabled:opacity-40';

interface StepReadoutLargeProps extends StepsProps {
  onPickNeutral: () => void;
  onResetColour: () => void;
}

/**
 * Edit's Lab tab: the six steps in two panels, TONE (D, K, S) and COLOUR
 * (C, M, Y), as the keys sit. COLOUR's header holds Pick neutral… and
 * Reset colour. On B&W, C, M, Y and S are greyed out.
 */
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
            <button
              type="button"
              disabled={bw}
              title="Sets C M Y from a grey patch"
              onClick={onPickNeutral}
              className={small}
            >
              Pick neutral…
            </button>
            <button type="button" disabled={bw} title="C M Y back to 0" onClick={onResetColour} className={small}>
              Reset colour
            </button>
          </div>
        </div>
        <div className={columns}>{STEP_GROUPS.colour.map(column)}</div>
      </div>
    </div>
  );
}
