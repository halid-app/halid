import { formatEv, type Assessment } from '../../domain/exposure';
import { cn } from '../../lib/cn';

/** Edit deck: "EV −0.3 Balanced", live with the corrections; the tooltip gives the hint. `null`: not rendered yet. */
export function ExposureReadout({ ev, verdict }: { ev: number | null; verdict: Assessment }) {
  const tone = verdict.warn ? 'text-fg' : 'text-fg-tertiary';
  return (
    <div data-component="ExposureReadout" title={verdict.sub} className="flex min-w-0 items-baseline gap-2.5">
      <span className="font-mono text-[10.5px] font-medium tracking-[.08em] text-fg-muted">EV</span>
      <span className={cn('font-mono text-[18px] leading-none font-medium tabular-nums', tone)}>
        {ev === null ? '—' : formatEv(ev)}
      </span>
      <span className={cn('min-w-0 truncate text-[11.5px]', tone)}>{verdict.word}</span>
    </div>
  );
}
