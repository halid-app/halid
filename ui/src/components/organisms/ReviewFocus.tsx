import { fmt } from '../../domain/formats';
import { SURROUNDS } from '../../domain/types';
import { useWindowSize } from '../../hooks/useWindowSize';
import { reviewCount, useApp } from '../../store/app';
import { useBefore, useCurRoll, useOpen } from '../../store/hooks';
import { selectedRange } from '../../store/selection';
import { useShallow } from 'zustand/react/shallow';
import { BeforeBadge } from '../atoms';
import { ReviewStrip } from './ReviewStrip';

const { go, setScreen } = useApp.getState();
const edit = (i: number) => {
  go(i);
  setScreen('detail');
};
/** A frame clicked; with Shift, the selection extended to it (FR-ROLL-03). */
const pick = (i: number, extend: boolean) => (extend ? useApp.getState().selectTo(i) : go(i));

/** Review, Strip and Single layouts: 3 frames (35mm) or 2 (120), or one, as large as the window allows. */
export function ReviewFocus() {
  const roll = useCurRoll();
  const open = useOpen();
  const active = useApp((s) => s.active);
  const selected = useApp(useShallow((s) => (s.selection ? selectedRange(s) : null)));
  const before = useBefore();
  const surround = useApp((s) => s.surroundReview);
  const single = useApp((s) => s.reviewMode === 'single');
  const count = useApp(reviewCount);
  const { w: W, h: H } = useWindowSize();
  if (!open || !roll) return null;
  const F = fmt(roll.format);
  const start = Math.floor(active / count) * count;
  const gap = single ? 16 : 14;
  const availH = H - 44 - 96 - 64 - 110;
  const fw = Math.max(100, Math.floor(Math.min((W - 120 - gap * (count - 1)) / count, availH * F.ar)));
  const fh = Math.round(fw / F.ar);
  return (
    <div
      data-component="ReviewFocus"
      className="relative flex min-h-0 flex-1 flex-col items-center justify-center overflow-hidden"
      style={{ background: SURROUNDS[surround].bg }}
    >
      {before && <BeforeBadge shows={before} className="absolute top-3 left-4" />}
      <ReviewStrip
        ids={open.frameIds.slice(start, start + count)}
        first={start}
        active={active}
        before={before}
        film={open.variant.meta.filmType}
        width={fw}
        height={fh}
        gap={gap}
        sprockets={F.sp}
        big={single}
        layout="focus"
        selected={selected}
        onFrameClick={pick}
        onFrameDoubleClick={edit}
      />
    </div>
  );
}
