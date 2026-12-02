import { formatEv } from '../../domain/exposure';
import { cn } from '../../lib/cn';

/** A caption's EV value, "+0.8 EV": white when the frame is flagged, grey when balanced. */
export function MeterMark({ ev, warn, className }: { ev: number; warn: boolean; className?: string }) {
  return (
    <span
      data-component="MeterMark"
      title="Exposure vs middle grey · white = check this frame"
      className={cn(
        'ml-auto flex-none pr-0.75 font-mono text-micro leading-none font-medium tracking-normal whitespace-nowrap tabular-nums',
        warn ? 'text-fg' : 'text-fg-tertiary',
        className,
      )}
    >
      {formatEv(ev)} EV
    </span>
  );
}
