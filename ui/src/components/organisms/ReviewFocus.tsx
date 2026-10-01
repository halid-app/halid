import { fmt } from '../../domain/formats';
import { useWindowSize } from '../../hooks/useWindowSize';
import { reviewCount, useApp } from '../../store/app';
import { useCurFrames, useCurRoll } from '../../store/hooks';
import { BeforeBadge } from '../atoms';
import { FilmStrip } from './FilmStrip';
import { FrameRail } from './FrameRail';
import { SURROUND_BG } from './surround';

/** Review, Strip and Single layouts: 3 frames (35mm) or 2 (120), or one, as large as the window allows. */
export function ReviewFocus() {
  const roll = useCurRoll();
  const frames = useCurFrames();
  const active = useApp((s) => s.active);
  const before = useApp((s) => s.before);
  const surround = useApp((s) => s.surroundReview);
  const single = useApp((s) => s.reviewMode === 'single');
  const count = useApp(reviewCount);
  const { go, setScreen } = useApp.getState();
  const { w: W, h: H } = useWindowSize();
  const F = fmt(roll);
  const start = Math.floor(active / count) * count;
  const gap = single ? 16 : 14;
  const availH = H - 44 - 96 - 64 - 110;
  const fw = Math.max(100, Math.floor(Math.min((W - 120 - gap * (count - 1)) / count, availH * F.ar)));
  const fh = Math.round(fw / F.ar);
  const items = Array.from({ length: count }, (_, j) => start + j)
    .filter((i) => i < frames.length)
    .map((i) => ({ frame: frames[i], index: i, active: i === active }));
  const edit = (i: number) => {
    go(i);
    setScreen('detail');
  };
  return (
    <div
      data-component="ReviewFocus"
      className="relative flex min-h-0 flex-1 flex-col items-center justify-center overflow-hidden"
      style={{ background: SURROUND_BG[surround] }}
    >
      {before && <BeforeBadge className="absolute top-3 left-4" />}
      <FilmStrip
        roll={roll}
        items={items}
        width={fw}
        height={fh}
        gap={gap}
        sprockets={F.sp}
        variant="review"
        before={before}
        big={single}
        frameTitle="Double-click or Z to edit"
        onFrameClick={go}
        onFrameDoubleClick={edit}
      >
        <FrameRail bw={roll.bw} items={items} width={fw} gap={gap} layout="focus" onFrameClick={go} />
      </FilmStrip>
    </div>
  );
}
