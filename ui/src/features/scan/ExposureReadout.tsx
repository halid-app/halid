import { EFFECTS, formatEv, tryText, type Assessment } from '../../domain/exposure';
import { correctionCommand } from '../../domain/steps';
import { keyLabel } from '../../keys/describe';
import { cn } from '../../lib/cn';

/** Edit deck: "EV −0.3 Balanced", live with the corrections. `null`: not rendered yet. */
export function ExposureReadout({ ev, verdict }: { ev: number | null; verdict: Assessment }) {
  const tone = verdict.warn ? 'text-fg' : 'text-fg-tertiary';
  return (
    <div data-component="ExposureReadout" className="flex min-w-0 items-baseline gap-2.5">
      <span className="font-mono text-label font-medium tracking-[.08em] text-fg-muted">EV</span>
      <span className={cn('font-mono text-readout-s leading-none font-medium tabular-nums', tone)}>
        {ev === null ? '—' : formatEv(ev)}
      </span>
      <span className={cn('min-w-0 truncate text-meta', tone)}>{verdict.word}</span>
    </div>
  );
}

/** Under it: what to try, each step by its key, "Try S (lighter) or D (less contrast)". Its line stays, so nothing moves. */
export function ExposureHint({ verdict }: { verdict: Assessment }) {
  const text = tryText(
    verdict,
    (r) =>
      `${keyLabel(correctionCommand(r.control, r.direction === 'increase' ? 1 : -1), ['edit'])} (${EFFECTS[r.effect]})`,
  );
  return (
    <div
      data-component="ExposureHint"
      title={text}
      className={cn('-mt-1.5 h-4 min-w-0 truncate text-meta', verdict.warn ? 'text-fg-secondary' : 'text-fg-muted')}
    >
      {text}
    </div>
  );
}
