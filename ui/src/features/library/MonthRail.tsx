import { useEffect, useState, type PointerEvent } from 'react';
import { rollSpan, type LibraryLayout } from '../../domain/libraryLayout';
import type { Month } from '../../domain/months';
import { cn } from '../../lib/cn';

/** Year labels closer than this, in pixels, would overlap: the lower one waits. */
const LABEL_ROOM = 14;

interface MonthRailProps {
  months: readonly Month[];
  layout: LibraryLayout;
  /** The list it follows, and how tall its view is. */
  scroller: HTMLElement | null;
  height: number;
  onGo: (month: number) => void;
}

/**
 * A long library's months down its right edge (FR-LIB-14): the years, a mark
 * per month, and where the view is. Pointing names a month; a click or a drag
 * goes to it.
 */
export function MonthRail({ months, layout, scroller, height, onGo }: MonthRailProps) {
  const [top, setTop] = useState(0);
  const [pointed, setPointed] = useState<{ month: number; y: number } | null>(null);
  const [dragging, setDragging] = useState(false);
  useEffect(() => {
    if (!scroller) return;
    const follow = () => setTop(scroller.scrollTop);
    follow();
    scroller.addEventListener('scroll', follow, { passive: true });
    return () => scroller.removeEventListener('scroll', follow);
  }, [scroller]);

  const total = Math.max(1, layout.total);
  // Where each month starts, its heading or its row, as a share of the list.
  const at = months.map((m) => (layout.bands[rollSpan(layout, m.first)[0]]?.top ?? 0) / total);
  const monthAt = (share: number) => {
    let m = 0;
    while (m + 1 < at.length && at[m + 1] <= share) m++;
    return m;
  };
  const current = monthAt((top + 1) / total);

  const years: { month: number; year: string }[] = [];
  let lastY = -LABEL_ROOM;
  months.forEach((m, i) => {
    const year = m.key.slice(0, 4);
    if (!year || year === months[i - 1]?.key.slice(0, 4) || at[i] * height - lastY < LABEL_ROOM) return;
    years.push({ month: i, year });
    lastY = at[i] * height;
  });

  const point = (e: PointerEvent<HTMLDivElement>) => {
    const box = e.currentTarget.getBoundingClientRect();
    const y = Math.min(Math.max(e.clientY - box.top, 0), box.height);
    const month = monthAt(y / Math.max(1, box.height));
    setPointed({ month, y });
    return month;
  };

  return (
    <div
      data-component="MonthRail"
      aria-hidden
      onPointerDown={(e) => {
        e.currentTarget.setPointerCapture(e.pointerId);
        setDragging(true);
        onGo(point(e));
      }}
      onPointerMove={(e) => {
        const was = pointed?.month;
        const m = point(e);
        if (dragging && m !== was) onGo(m);
      }}
      onPointerUp={(e) => {
        setDragging(false);
        const box = e.currentTarget.getBoundingClientRect();
        if (e.clientX < box.left || e.clientX > box.right || e.clientY < box.top || e.clientY > box.bottom)
          setPointed(null);
      }}
      onPointerLeave={() => !dragging && setPointed(null)}
      className="relative w-10 flex-none cursor-pointer border-l border-line-subtle select-none"
    >
      <div
        className="absolute inset-x-1 min-h-1 rounded-[2px] bg-fg/12"
        style={{ top: `${(top / total) * 100}%`, height: `${(Math.min(height, total) / total) * 100}%` }}
      />
      {months.map((m, i) =>
        m.key ? (
          <div
            key={m.key}
            className={cn(
              'absolute right-1 h-px',
              years.some((y) => y.month === i) ? 'w-2' : 'w-1',
              i === current ? 'bg-fg' : 'bg-fg-faint',
            )}
            style={{ top: `${at[i] * 100}%` }}
          />
        ) : null,
      )}
      {years.map(({ month, year }) => (
        <span
          key={year}
          className={cn(
            'absolute left-1 -translate-y-1/2 font-mono text-[9px] font-semibold tracking-[.04em]',
            months[current].key.startsWith(year) ? 'text-fg' : 'text-fg-muted',
          )}
          // Inside the rail at its ends.
          style={{ top: `clamp(6px, ${at[month] * 100}%, calc(100% - 6px))` }}
        >
          {year}
        </span>
      ))}
      {pointed && (
        <span
          className="pointer-events-none absolute right-full mr-2 -translate-y-1/2 rounded-control border border-line-popover bg-toast px-2 py-1 font-mono text-[11px] whitespace-nowrap text-fg shadow-[0_8px_24px_rgba(0,0,0,.5)]"
          style={{ top: pointed.y }}
        >
          {months[pointed.month].label}
        </span>
      )}
    </div>
  );
}
