import { cn } from '../lib/cn';
import { SprocketBand } from './SprocketBand';

/** A strip with no frames on it yet: where a roll will go. */
export function EmptyStrip({ className }: { className?: string }) {
  const perf = (
    <SprocketBand pitch={17.5} height={14} holeHeight={7} colour="var(--color-perforation-empty)" offset={0} />
  );
  return (
    <div data-component="EmptyStrip" className={cn('bg-film-base px-2.5', className)}>
      {perf}
      <div className="flex gap-2.5">
        {[0, 1, 2].map((i) => (
          <div key={i} className="aspect-[1.5] flex-1 border border-dashed border-selected" />
        ))}
      </div>
      {perf}
      <div className="flex h-4.5 items-center font-mono text-badge font-medium tracking-[.12em] text-edge">
        ▸ 00 00A ▸ 01 01A
      </div>
    </div>
  );
}
