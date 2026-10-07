import type { Levels, RenderStats } from '../../backend/contract.gen';
import { levelText } from '../../domain/density';
import { channelPaths } from '../../domain/exposure';

/** The density the levels view spans, as the render's density histogram does (SPEC §9.4). */
const DENSITY_MAX = 2.2;

const at = (d: number) => `${(Math.max(0, Math.min(DENSITY_MAX, d)) / DENSITY_MAX) * 100}%`;

/** A point on a channel's well: neutral, never orange (it is about the photo). */
function Mark({ d, title }: { d: number; title: string }) {
  return (
    <div
      title={title}
      className="absolute -top-0.5 -bottom-0.5 -ml-px w-0.5 bg-on-photo outline outline-1 outline-black"
      style={{ left: at(d) }}
    />
  );
}

/**
 * Edit's Levels tab: each channel's uncorrected density, 0 to 2.2 D, with
 * the black and white points the render drew on it, and their values.
 */
export function LevelsHistogram({ stats, locked }: { stats: RenderStats | null | undefined; locked: boolean }) {
  const channels = channelPaths(stats?.density ?? []);
  const points: Levels | null = stats?.points ?? null;
  return (
    <div data-component="LevelsHistogram" className="flex min-h-0 flex-1 flex-col gap-1.5">
      <div className="flex items-baseline gap-2 font-mono text-[10.5px] font-medium tracking-[.08em] text-fg-muted">
        <span>DENSITY · LEVELS IN USE</span>
        <div className="flex-1" />
        {locked && <span className="text-accent">LOCKED</span>}
      </div>
      {channels.map((ch, c) => (
        <div key={ch.label} className="grid min-h-0 flex-1 grid-cols-[12px_minmax(0,1fr)_72px] items-stretch gap-2">
          <span className="self-center font-mono text-[10px] font-medium text-fg-tertiary">{ch.label}</span>
          <div className="relative min-h-0 border border-well-line bg-well">
            <svg viewBox="0 0 192 64" preserveAspectRatio="none" className="absolute inset-0 size-full" aria-hidden>
              <path
                d={ch.path}
                fill="#6a6a68"
                fillOpacity={0.5}
                stroke="#cfcfcc"
                strokeWidth={1}
                vectorEffect="non-scaling-stroke"
              />
            </svg>
            {points && (
              <>
                <Mark d={points.lo[c]} title="Black point" />
                <Mark d={points.hi[c]} title="White point" />
              </>
            )}
          </div>
          <span className="self-center text-right font-mono text-[10.5px] font-medium text-fg-soft tabular-nums">
            {points ? levelText(points, c) : '—'}
          </span>
        </div>
      ))}
      <div className="flex justify-between pr-20 pl-5 font-mono text-[10px] text-fg-faint">
        <span>0.0 D</span>
        <span>{DENSITY_MAX.toFixed(1)} D</span>
      </div>
    </div>
  );
}
