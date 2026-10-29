import { memo } from 'react';
import type { FrameState } from '../../backend/contract.gen';
import { cn } from '../../lib/cn';

/** Tick height and fill show state: accepted full and light, corrected 60%, auto 28%, skipped hollow. */
const tick = (state: FrameState) => {
  switch (state) {
    case 'accepted':
      return { h: '100%', cls: 'bg-highlight border-transparent' };
    case 'skipped':
      return { h: '100%', cls: 'bg-transparent border-fg-faint' };
    case 'corrected':
      return { h: '60%', cls: 'bg-fg-tertiary border-transparent' };
    default:
      return { h: '28%', cls: 'bg-tick-auto border-transparent' };
  }
};

interface RollNavigatorProps {
  /** Each frame's state, in frame order. */
  states: readonly FrameState[];
  per: number;
  active: number;
  onGo: (i: number) => void;
  height: number;
}

/** One tick per frame, grouped by strip; the current strip is outlined in the accent. */
export const RollNavigator = memo(function RollNavigator({ states, per, active, onGo, height }: RollNavigatorProps) {
  const current = Math.floor(active / per);
  const strips = Array.from({ length: Math.ceil(states.length / per) }, (_, st) =>
    states.slice(st * per, st * per + per),
  );
  return (
    <div data-component="RollNavigator" className="flex min-w-0 gap-[3px]" style={{ height }}>
      {strips.map((group, st) => (
        <div
          key={st}
          onClick={() => onGo(st * per)}
          className={cn(
            'flex min-w-0 cursor-pointer gap-0.5 border p-0.5',
            st === current ? 'border-accent' : 'border-well-line',
          )}
          style={{ flex: group.length }}
        >
          {group.map((state, j) => {
            const i = st * per + j;
            const t = tick(state);
            return (
              <div
                key={i}
                onClick={(e) => {
                  e.stopPropagation();
                  onGo(i);
                }}
                className="flex min-w-0 flex-1 flex-col justify-end"
              >
                <div
                  className={cn('border border-b-2', t.cls, i === active ? 'border-b-accent' : 'border-b-transparent')}
                  style={{ height: t.h }}
                />
              </div>
            );
          })}
        </div>
      ))}
    </div>
  );
});
