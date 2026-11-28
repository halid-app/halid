import { fmt } from '../../domain/formats';
import { SURROUNDS } from '../../domain/types';
import { useWindowSize } from '../../hooks/useWindowSize';
import { pageSize, useApp } from '../../store/app';
import { useBefore, useCurRoll, useOpen } from '../../store/hooks';
import { BeforeBadge } from '../../ui';
import { useEffect } from 'react';
import { OfflineBanner } from './OfflineBanner';
import { fetchAhead, ReviewStrip } from './ReviewStrip';

/** Review, Strip and Single layouts: 3 frames (35mm) or 2 (120), or one, as large as the window allows. */
export function ReviewFocus() {
  const roll = useCurRoll();
  const open = useOpen();
  const active = useApp((s) => s.active);
  const before = useBefore();
  const surround = useApp((s) => s.surroundReview);
  const single = useApp((s) => s.reviewMode === 'single');
  const count = useApp(pageSize);
  const { w: W, h: H } = useWindowSize();
  const F = fmt(roll?.format ?? '35mm');
  const start = Math.floor(active / count) * count;
  const gap = single ? 16 : 14;
  const availH = H - 44 - 96 - 64 - 110;
  const fw = Math.max(100, Math.floor(Math.min((W - 120 - gap * (count - 1)) / count, availH * F.ar)));
  const fh = Math.round(fw / F.ar);
  // The next strip at its own size, ahead of time (SPEC §9.4).
  const next = open?.frameIds.slice(start + count, start + 2 * count).join(' ') ?? '';
  useEffect(() => fetchAhead(next ? next.split(' ') : [], fw, fh), [next, fw, fh]);
  if (!open || !roll) return null;
  return (
    <div
      data-component="ReviewFocus"
      className="relative flex min-h-0 flex-1 flex-col items-center justify-center overflow-hidden"
      style={{ background: SURROUNDS[surround].bg }}
    >
      {before && <BeforeBadge shows={before} className="absolute top-3 left-4" />}
      <div className="absolute inset-x-0 top-0">
        <OfflineBanner />
      </div>
      <ReviewStrip
        ids={open.frameIds.slice(start, start + count)}
        first={start}
        width={fw}
        height={fh}
        gap={gap}
        sprockets={F.sp}
        layout="focus"
      />
    </div>
  );
}
