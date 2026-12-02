import { memo } from 'react';
import type { FrameState } from '../../backend/contract.gen';
import { STATE_LABELS } from '../../domain/states';
import { cn } from '../../lib/cn';

/** Tick height and fill show state: accepted full and light, corrected 60%, auto 28%, skipped hollow. */
const TICKS = {
  accepted: { h: '100%', cls: 'bg-highlight border-transparent' },
  corrected: { h: '60%', cls: 'bg-fg-tertiary border-transparent' },
  auto: { h: '28%', cls: 'bg-tick-auto border-transparent' },
  skipped: { h: '100%', cls: 'bg-transparent border-fg-faint' },
} as const satisfies Record<FrameState, { h: string; cls: string }>;

const Tick = ({ state, active = false }: { state: FrameState; active?: boolean }) => (
  <div
    className={cn('border', TICKS[state].cls, active && 'border-b-2 border-b-accent')}
    style={{ height: TICKS[state].h }}
  />
);

/** What the ticks mean, drawn with the ticks themselves. */
export function NavigatorLegend() {
  return (
    <>
      {(['accepted', 'corrected', 'auto', 'skipped'] as const).map((state) => (
        <span key={state} className="flex items-end gap-1.25">
          <span className="flex h-2.5 w-1.25 flex-col justify-end">
            <Tick state={state} />
          </span>
          {STATE_LABELS[state]}
        </span>
      ))}
    </>
  );
}

interface RollNavigatorProps {
  states: readonly FrameState[];
  /** Frames to a group: a strip, or Review's page in Strip and Single. */
  per: number;
  active: number;
  onGo: (i: number) => void;
  height: number;
}

/** One tick per frame, grouped by strip; the current group is outlined in the accent. Every point of it goes to a frame. */
export const RollNavigator = memo(function RollNavigator({ states, per, active, onGo, height }: RollNavigatorProps) {
  const current = Math.floor(active / per);
  const strips = Array.from({ length: Math.ceil(states.length / per) }, (_, st) =>
    states.slice(st * per, st * per + per),
  );
  // A frame a group (Single): only the one on show is outlined, so a roll's ticks fit a narrow bar.
  const tight = per === 1;
  return (
    <div
      data-component="RollNavigator"
      className={cn('flex min-w-0', tight ? 'gap-px' : 'gap-0.75')}
      style={{ height }}
    >
      {strips.map((group, st) => (
        <div
          key={st}
          className={cn(
            'flex min-w-0',
            !tight && 'px-px',
            st === current ? 'border border-accent' : tight ? 'border-0' : 'border border-well-line',
          )}
          style={{ flex: group.length }}
        >
          {group.map((state, j) => {
            const i = st * per + j;
            return (
              <div
                key={i}
                onClick={() => onGo(i)}
                className={cn('flex min-w-0 flex-1 cursor-pointer flex-col justify-end py-0.5', !tight && 'px-px')}
              >
                <Tick state={state} active={i === active} />
              </div>
            );
          })}
        </div>
      ))}
    </div>
  );
});
