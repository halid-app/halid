// A long list that draws only the bands near the screen (NFR-PERF-08): the
// layout says where every band is, so the list keeps its full height and the
// rest stay out of the DOM. Bands that come into view while it scrolls fast
// draw without their pictures (`still` false) until it settles, so a fling
// through hundreds of rolls loads none of the thumbnails it passes.
import { useEffect, useRef, useState, type ReactNode, type Ref, type UIEvent } from 'react';
import { bandsNear, type LibraryLayout } from '../../domain/libraryLayout';
import { cn } from '../../lib/cn';

/** Faster than this, in pixels per millisecond, between two scroll events close together, is a fling. */
const FAST = 2.5;
/** Two scroll events this close, in milliseconds, are one movement. */
const CONTINUOUS_MS = 100;
/** Still for this long, it has settled. */
const SETTLE_MS = 150;

interface VirtualScrollerProps {
  layout: LibraryLayout;
  /** The view's height: what's drawn is a view's worth either side of it too. */
  height: number;
  /** `data-scroller`: what half-page scrolling moves through (store/scroll.ts). */
  name: string;
  /** Band `b`, positioned; `still` false while its pictures wait. */
  band: (b: number, still: boolean) => ReactNode;
  onScroll?: (top: number) => void;
  ref?: Ref<HTMLDivElement>;
  className?: string;
  'data-screen-label'?: string;
}

export function VirtualScroller({
  layout,
  height,
  name,
  band,
  onScroll,
  ref,
  className,
  ...rest
}: VirtualScrollerProps) {
  const [top, setTop] = useState(0);
  const [fast, setFast] = useState(false);
  /** The bands drawn when it last settled: they keep their pictures through a fling. */
  const [settled, setSettled] = useState<[number, number]>([0, -1]);
  const last = useRef({ top: 0, at: 0 });
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);

  const near = (at: number) => bandsNear(layout, at, height, height);
  const [first, end] = near(top);

  const scrolled = (e: UIEvent<HTMLDivElement>) => {
    const now = performance.now();
    const at = e.currentTarget.scrollTop;
    const was = last.current;
    const flinging = now - was.at < CONTINUOUS_MS && Math.abs(at - was.top) / Math.max(1, now - was.at) > FAST;
    last.current = { top: at, at: now };
    setTop(at);
    onScroll?.(at);
    clearTimeout(timer.current);
    if (flinging && !fast) {
      setSettled(near(was.top));
      setFast(true);
    }
    if (flinging || fast)
      timer.current = setTimeout(() => {
        setFast(false);
        setSettled(near(last.current.top));
      }, SETTLE_MS);
  };

  const bands: ReactNode[] = [];
  for (let b = first; b <= end; b++) {
    const { top: y, height: h } = layout.bands[b];
    bands.push(
      <div key={b} data-band={b} className="absolute inset-x-0" style={{ top: y, height: h }}>
        {band(b, !fast || (b >= settled[0] && b <= settled[1]))}
      </div>,
    );
  }
  return (
    <div
      ref={ref}
      data-scroller={name}
      onScroll={scrolled}
      // Not a Tab stop (Chromium makes a scroller one): keys move through what it shows.
      tabIndex={-1}
      className={cn('overflow-auto', className)}
      {...rest}
    >
      <div className="relative" style={{ height: layout.total }}>
        {bands}
      </div>
    </div>
  );
}
