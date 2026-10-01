import { memo } from 'react';
import type { Frame } from '../../domain/types';
import { cn } from '../../lib/cn';

/** Tick height and fill show state: accepted full and light, corrected 60%, auto 28%, skipped hollow. */
const tick = (f: Frame) => {
  switch (f.state) {
    case 'ACCEPTED':
      return { h: '100%', cls: 'bg-highlight border-transparent' };
    case 'SKIPPED':
      return { h: '100%', cls: 'bg-transparent border-fg-faint' };
    case 'CORRECTED':
      return { h: '60%', cls: 'bg-fg-tertiary border-transparent' };
    default:
      return { h: '28%', cls: 'bg-tick-auto border-transparent' };
  }
};

interface RollNavigatorProps {
  frames: Frame[];
  per: number;
  active: number;
  onGo: (i: number) => void;
  height: number;
}

/** One tick per frame, grouped by strip; the current strip is outlined in the accent. */
export const RollNavigator = memo(function RollNavigator({ frames, per, active, onGo, height }: RollNavigatorProps) {
  const current = Math.floor(active / per);
  const strips = Array.from({ length: Math.ceil(frames.length / per) }, (_, st) =>
    frames.slice(st * per, st * per + per),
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
          {group.map((f, j) => {
            const i = st * per + j;
            const t = tick(f);
            return (
              <div
                key={f.n}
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
