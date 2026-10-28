import { useEffect, useRef } from 'react';
import { fmt } from '../../domain/formats';
import { SURROUNDS } from '../../domain/types';
import { useWindowSize } from '../../hooks/useWindowSize';
import { useApp } from '../../store/app';
import { useBefore, useCurRoll, useOpen } from '../../store/hooks';
import { selectedRange } from '../../store/selection';
import { useShallow } from 'zustand/react/shallow';
import { BeforeBadge } from '../atoms';
import { ReviewStrip } from './ReviewStrip';

const GAP = 10;

/** Keep the active strip in view, centring it when it scrolls in. */
function useScrollActiveStrip(scroller: React.RefObject<HTMLDivElement | null>, strip: number, scan: string) {
  useEffect(() => {
    const id = requestAnimationFrame(() => {
      const sc = scroller.current;
      const el = sc?.querySelector<HTMLElement>(`[data-strip-row="${strip}"]`);
      if (!sc || !el) return;
      const top = el.offsetTop;
      const bottom = top + el.offsetHeight;
      if (top < sc.scrollTop + 8 || bottom > sc.scrollTop + sc.clientHeight - 8)
        sc.scrollTop = Math.max(0, top - Math.max(16, (sc.clientHeight - el.offsetHeight) / 2));
    });
    return () => cancelAnimationFrame(id);
  }, [scroller, strip, scan]);
}

const { go, setScreen, locate } = useApp.getState();
const edit = (i: number) => {
  go(i);
  setScreen('detail');
};
/** A frame clicked; with Shift, the selection extended to it (FR-ROLL-03). */
const pick = (i: number, extend: boolean) => (extend ? useApp.getState().selectTo(i) : go(i));

/** Review, Overview layout: every strip stacked, each with its caption rail. */
export function ReviewGrid() {
  const roll = useCurRoll();
  const open = useOpen();
  const active = useApp((s) => s.active);
  const selected = useApp(useShallow((s) => (s.selection ? selectedRange(s) : null)));
  const before = useBefore();
  const surround = useApp((s) => s.surroundReview);
  const { w: W } = useWindowSize();
  const scroller = useRef<HTMLDivElement>(null);
  const F = fmt(roll?.format ?? '35mm');
  const per = open?.framesPerStrip ?? F.per;
  useScrollActiveStrip(scroller, Math.floor(active / per), open?.scan.id ?? '');
  if (!open || !roll) return null;
  const fw = Math.max(80, Math.floor(Math.min((W - 96 - GAP * (per - 1)) / per, 230 * F.ar, 300)));
  const fh = Math.round(fw / F.ar);
  const strips: number[] = [];
  for (let k = 0; k < open.frameIds.length; k += per) strips.push(k);

  return (
    <div
      ref={scroller}
      data-component="ReviewGrid"
      data-scroller="review"
      // Not a Tab stop (Chromium makes a scroller one): keys move through what it shows.
      tabIndex={-1}
      className="relative min-h-0 flex-1 overflow-auto"
      style={{ background: SURROUNDS[surround].bg }}
    >
      {before && <BeforeBadge shows={before} className="sticky top-3 left-4 z-2 -mb-5 w-max" />}
      {open.offline && (
        <div className="flex justify-center pt-3">
          <div className="flex h-[30px] items-center gap-3 rounded-control border border-line-strong bg-app pr-1.5 pl-3 text-small text-fg-secondary">
            Drive not connected — cached thumbnails, review disabled
            <button
              type="button"
              onClick={() => void locate(roll.id)}
              className="h-[22px] rounded-control border border-line-strong px-2.5 text-[11.5px] text-fg"
            >
              Locate…
            </button>
          </div>
        </div>
      )}
      <div className="flex flex-col items-center gap-7 px-6 pt-7 pb-10">
        {strips.map((k, st) => (
          <div key={st} data-strip-row={st} data-component="ReviewStrip">
            <ReviewStrip
              ids={open.frameIds.slice(k, k + per)}
              first={k}
              active={active}
              before={before}
              film={open.variant.meta.filmType}
              width={fw}
              height={fh}
              gap={GAP}
              sprockets={F.sp}
              layout="grid"
              selected={selected}
              onFrameClick={pick}
              onFrameDoubleClick={edit}
            />
          </div>
        ))}
      </div>
    </div>
  );
}
