import { useMemo } from 'react';
import { backend } from '../../backend';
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
  const frame = useFrame(useActive().id);
  const before = useApp((s) => s.before);
  const surround = useApp((s) => s.surroundEdit);
  const ctl = useApp((s) => s.ctl);
  const { w: W, h: H } = useWindowSize();
  const scan = open?.scan.id;
  const variant = open?.variant.meta.id;
  const picture = useMemo(() => {
    if (!scan || !variant || !frame) return { src: '' };
    const p = backend().previews.frame(
      { scan, variant, frame: frame.id, index: frame.index },
      frame.rev,
      'detail',
      before,
    );
    // The Tone and Color tabs' controls, faked until they are settings (M2).
    return { ...p, filter: [p.filter, extraFilter(ctl)].filter(Boolean).join(' ') };
  }, [scan, variant, frame, before, ctl]);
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
      />
    </div>
  );
}
