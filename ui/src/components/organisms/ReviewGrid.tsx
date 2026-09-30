import { useEffect, useRef } from 'react';
import { fmt } from '../../domain/formats';
import { correctionsText } from '../../domain/steps';
import { useWindowSize } from '../../hooks/useWindowSize';
import { useApp } from '../../store/app';
import { useCurFrames, useCurRoll } from '../../store/hooks';
import { BeforeBadge } from '../atoms';
import { FilmStrip, type StripItem } from './FilmStrip';
import { FrameRail } from './FrameRail';
import { SURROUND_BG } from './surround';

const GAP = 10;

/** Keep the active strip in view, centring it when it scrolls in. */
function useScrollActiveStrip(scroller: React.RefObject<HTMLDivElement | null>, strip: number, rollId: string) {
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
  }, [scroller, strip, rollId]);
}

/** Review, Overview layout: every strip stacked, each with its caption rail. */
export function ReviewGrid() {
  const roll = useCurRoll();
  const frames = useCurFrames();
  const active = useApp((s) => s.active);
  const before = useApp((s) => s.before);
  const surround = useApp((s) => s.surroundReview);
  const { go, setScreen, locate } = useApp.getState();
  const { w: W } = useWindowSize();
  const scroller = useRef<HTMLDivElement>(null);
  const F = fmt(roll);
  const fw = Math.max(80, Math.floor(Math.min((W - 96 - GAP * (F.per - 1)) / F.per, 230 * F.ar, 300)));
  const fh = Math.round(fw / F.ar);
  const strips: StripItem[][] = [];
  for (let k = 0; k < frames.length; k += F.per)
    strips.push(frames.slice(k, k + F.per).map((frame, j) => ({ frame, index: k + j, active: k + j === active })));
  useScrollActiveStrip(scroller, Math.floor(active / F.per), roll.id);

  const edit = (i: number) => {
    go(i);
    setScreen('detail');
  };
  return (
    <div
      ref={scroller}
      data-component="ReviewGrid"
      data-scroller="review"
      className="relative min-h-0 flex-1 overflow-auto"
      style={{ background: SURROUND_BG[surround] }}
    >
      {before && <BeforeBadge className="sticky top-3 left-4 z-2 -mb-5 w-max" />}
      {roll.offline && (
        <div className="flex justify-center pt-3">
          <div className="flex h-[30px] items-center gap-3 rounded-control border border-line-strong bg-app pr-1.5 pl-3 text-small text-fg-secondary">
            Drive not connected — cached thumbnails, review disabled
            <button
              type="button"
              onClick={() => locate(roll.id)}
              className="h-[22px] rounded-control border border-line-strong px-2.5 text-[11.5px] text-fg"
            >
              Locate…
            </button>
          </div>
        </div>
      )}
      <div className="flex flex-col items-center gap-7 px-6 pt-7 pb-10">
        {strips.map((items, st) => (
          <div key={st} data-strip-row={st} data-component="ReviewStrip">
            <FilmStrip
              roll={roll}
              items={items}
              width={fw}
              height={fh}
              gap={GAP}
              sprockets={F.sp}
              variant="review"
              before={before}
              frameTitle="Double-click or Z to edit"
              onFrameClick={go}
              onFrameDoubleClick={edit}
              edgeMiddle={(f) => correctionsText(roll, f.steps)}
            >
              <FrameRail bw={roll.bw} items={items} width={fw} gap={GAP} layout="grid" onFrameClick={go} />
            </FilmStrip>
          </div>
        ))}
      </div>
    </div>
  );
}
