import { useLayoutEffect, useRef, type MouseEvent } from 'react';
import { calendarGrid, formatDay, isSameDay, monthTitle } from '../../domain/dates';
import { dateKeys } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { CapsLabel } from '../../ui';
import { useApp } from '../../store/app';
import { useDense } from '../../ui';
import type { DatePickerState } from '../../store/pickers';

interface DatePickerProps {
  dp: DatePickerState;
  from: Date | null;
  to: Date | null;
  single: boolean;
}

const today = () => {
  const d = new Date();
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
};

/** Focus stays in the text field, so typing still works: every control acts on mousedown and prevents the blur. */
export function DatePicker({ dp, from, to, single }: DatePickerProps) {
  const dense = useDense();
  const { dpMove, dpPick, dpSet } = useApp.getState();
  const keys = dateKeys();
  const now = today();
  const box = useRef<HTMLDivElement>(null);
  const day = useRef<HTMLButtonElement>(null);
  // A short window's scroller hides its last weeks (#699): it shows whole where there's room, never at the cost of its field, and the cursor's day always.
  useLayoutEffect(() => {
    for (const el of [box.current, box.current?.parentElement, day.current]) el?.scrollIntoView({ block: 'nearest' });
  }, [dp]);
  const hold = (fn: () => void) => (e: MouseEvent) => {
    e.preventDefault();
    fn();
  };
  const picking = single
    ? 'SHOT ON'
    : dp.field === 'from'
      ? 'PICK START DATE'
      : `PICK END DATE${from ? ` · FROM ${formatDay(from).toUpperCase()}` : ''}`;

  return (
    <div
      ref={box}
      data-component="DatePicker"
      onMouseDown={(e) => e.preventDefault()}
      className={cn(
        'absolute left-0 z-35 flex w-67 flex-col gap-2 rounded-control border border-line-popover bg-raised px-2.5 pt-2.5 pb-2 shadow-popover',
        // Under the date box, the row's first line: its choices can wrap under it.
        dense ? 'top-8' : 'top-9.5',
      )}
    >
      <div className="flex items-center gap-1.5">
        <button
          type="button"
          aria-label="Previous month"
          onMouseDown={hold(() => dpMove(0, -1))}
          className="h-6 w-6.5 rounded-control border border-line text-fg-secondary hover:text-fg"
        >
          ‹
        </button>
        <span className="flex-1 text-center text-control font-medium">{monthTitle(dp.month)}</span>
        <button
          type="button"
          aria-label="Next month"
          onMouseDown={hold(() => dpMove(0, 1))}
          className="h-6 w-6.5 rounded-control border border-line text-fg-secondary hover:text-fg"
        >
          ›
        </button>
      </div>
      <CapsLabel>{picking}</CapsLabel>
      <div className="grid grid-cols-7 gap-0.5">
        {['M', 'T', 'W', 'T', 'F', 'S', 'S'].map((l, i) => (
          <span
            key={i}
            className="flex h-4.5 items-center justify-center font-mono text-badge font-medium text-fg-muted"
          >
            {l}
          </span>
        ))}
        {calendarGrid(dp.month).map(({ date, inMonth }) => {
          // The months either side are left out, so only the days after today are dim; the cursor's month is the one shown.
          if (!inMonth) return <span key={date.getTime()} aria-hidden className="h-7.5" />;
          const selected = (!!from && isSameDay(date, from)) || (!!to && isSameDay(date, to));
          const inRange = !!from && !!to && date > from && date < to;
          const cursor = isSameDay(date, dp.hi);
          return (
            <button
              key={date.getTime()}
              ref={cursor ? day : undefined}
              type="button"
              onMouseDown={hold(() => dpPick(date))}
              className={cn(
                'h-7.5 rounded-badge border-0 font-mono text-small tabular-nums underline-offset-3 outline-1 -outline-offset-1 hover:outline-line-emphasis',
                selected ? 'bg-highlight font-semibold text-app' : inRange ? 'bg-line-page' : 'bg-transparent',
                !selected && (date > now ? 'text-fg-tertiary' : 'text-fg'),
                cursor ? 'outline-accent' : 'outline-transparent',
                isSameDay(date, now) && !selected && 'underline',
              )}
            >
              {date.getDate()}
            </button>
          );
        })}
      </div>
      <div className="flex items-center gap-2.5 border-t border-line-card pt-1">
        <button
          type="button"
          onMouseDown={hold(() => dpPick(now))}
          className="h-5.5 px-2 text-meta text-fg-secondary hover:text-fg"
        >
          Today
        </button>
        <button
          type="button"
          onMouseDown={hold(() => dpSet(dp.target, dp.field, ''))}
          className="h-5.5 px-2 text-meta text-fg-secondary hover:text-fg"
        >
          Clear
        </button>
        <div className="flex-1" />
        <span className="font-mono text-micro text-fg-tertiary">
          {keys.day} day · {keys.month} month · {keys.pick}
        </span>
      </div>
    </div>
  );
}
