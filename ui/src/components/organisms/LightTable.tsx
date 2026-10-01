import { useEffect, useMemo } from 'react';
import { backend } from '../../backend';
import { shown } from '../../backend/latency';
import { fmt } from '../../domain/formats';
import { useWindowSize } from '../../hooks/useWindowSize';
import { useApp } from '../../store/app';
import { useActive, useCurRoll, useFrame, useOpen } from '../../store/hooks';
import { BeforeBadge, Frame } from '../atoms';
import { extraFilter, frameTransform } from './DetailControls';
import { SURROUND_BG } from './surround';

/** Edit: the frame as large as possible, directly on the Edit surround. */
export function LightTable() {
  const roll = useCurRoll();
  const open = useOpen();
  const { id, index } = useActive();
  const frame = useFrame(id);
  const next = useFrame(open?.frameIds[index + 1]);
  const before = useApp((s) => s.before);
  const surround = useApp((s) => s.surroundEdit);
  const ctl = useApp((s) => s.ctl);
  const { w: W, h: H } = useWindowSize();
  const scan = open?.scan.id;
  const variant = open?.variant.meta.id;
  const picture = useMemo(() => {
    if (!scan || !variant || !frame) return { src: '' };
    const ref = { scan, variant, frame: frame.id, index: frame.index };
    const previews = backend().previews;
    // After a change the tile shows first, then the detail render (NFR-PERF-01, -02).
    const tile = previews.frame(ref, frame.rev, 'tile', before);
    const detail = previews.frame(ref, frame.rev, 'detail', before);
    // The Tone and Color tabs' controls, faked until they are settings (M2).
    return { ...detail, placeholder: tile.src, filter: [detail.filter, extraFilter(ctl)].filter(Boolean).join(' ') };
  }, [scan, variant, frame, before, ctl]);
  // The next frame's detail, ahead of time.
  useEffect(() => {
    if (!scan || !variant || !next) return;
    const ref = { scan, variant, frame: next.id, index: next.index };
    const src = backend().previews.frame(ref, next.rev, 'detail', false).src;
    if (src) new Image().src = src;
  }, [scan, variant, next]);
  if (!roll || !frame) return null;
  const F = fmt(roll.format);
  const availH = H - 44 - 214 - 40;
  const w = Math.max(100, Math.floor(Math.min(W - 64, availH * F.ar)));
  return (
    <div
      data-component="LightTable"
      className="relative flex min-h-0 flex-1 items-center justify-center overflow-hidden"
      style={{ background: SURROUND_BG[surround] }}
    >
      {before && <BeforeBadge className="absolute top-3 left-4" />}
      <Frame
        picture={picture}
        width={w}
        height={Math.round(w / F.ar)}
        style={{ transform: frameTransform(ctl), outline: 'none' }}
        onShown={() => shown(frame.id, 'detail')}
      />
    </div>
  );
}
