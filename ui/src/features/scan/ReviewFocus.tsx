import { fmt } from '../../domain/formats';
import { SURROUNDS } from '../../domain/types';
import { pageSize, useApp } from '../../store/app';
import { useBefore, useCurRoll, useOpen } from '../../store/hooks';
import { BeforeBadge } from '../../ui';
import { useEffect, useState } from 'react';
import { useLaidOutSize } from '../../lib/size';
import { OfflineBanner } from './OfflineBanner';
import { fetchAhead, ReviewStrip } from './ReviewStrip';

/** Review, Strip and Single layouts: a page of 3 or 2 frames of a strip (§5.1), or one, as large as the window allows. */
export function ReviewFocus() {
  const roll = useCurRoll();
  const open = useOpen();
  const active = useApp((s) => s.active);
  const before = useBefore();
  const surround = useApp((s) => s.surroundReview);
  const single = useApp((s) => s.reviewMode === 'single');
  const count = useApp(pageSize);
  const [el, setEl] = useState<HTMLDivElement | null>(null);
  const box = useLaidOutSize(el);
  const F = fmt(roll?.format ?? '35mm');
  const start = Math.floor(active / count) * count;
  const gap = single ? 16 : 14;
  // The page's header and bar are outside the box; inside, the strip's sprockets, edge print and caption (none in Single), and a margin.
  const chrome = single ? 131 : 169;
  const fw = box
    ? Math.max(100, Math.floor(Math.min((box.width - 120 - gap * (count - 1)) / count, (box.height - chrome) * F.ar)))
    : 0;
  const fh = Math.round(fw / F.ar);
  // The next strip at its own size, ahead of time (SPEC §9.4).
  const next = open?.frameIds.slice(start + count, start + 2 * count).join(' ') ?? '';
  useEffect(() => {
    if (fw) fetchAhead(next ? next.split(' ') : [], fw, fh);
  }, [next, fw, fh]);
  if (!open || !roll) return null;
  return (
    <div
      ref={setEl}
      data-component="ReviewFocus"
      className="relative flex min-h-0 flex-1 flex-col items-center justify-center overflow-hidden"
      style={{ background: SURROUNDS[surround].bg }}
    >
      {before && <BeforeBadge shows={before} className="absolute top-3 left-4" />}
      <div className="absolute inset-x-0 top-0">
        <OfflineBanner />
      </div>
      {fw > 0 && (
        <ReviewStrip
          ids={open.frameIds.slice(start, start + count)}
          first={start}
          width={fw}
          height={fh}
          gap={gap}
          sprockets={F.sp}
          layout={single ? 'single' : 'focus'}
        />
      )}
    </div>
  );
}
