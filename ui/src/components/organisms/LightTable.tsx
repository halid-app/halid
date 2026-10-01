import { useMemo } from 'react';
import { fmt } from '../../domain/formats';
import { useWindowSize } from '../../hooks/useWindowSize';
import { look, photoUrl } from '../../mock/preview';
import { useApp } from '../../store/app';
import { useCurFrames, useCurRoll } from '../../store/hooks';
import { BeforeBadge, Frame } from '../atoms';
import { extraLook, frameTransform } from './DetailControls';
import { SURROUND_BG } from './surround';

/** Edit: the frame as large as possible, directly on the Edit surround. */
export function LightTable() {
  const roll = useCurRoll();
  const frames = useCurFrames();
  const active = Math.min(
    useApp((s) => s.active),
    frames.length - 1,
  );
  const before = useApp((s) => s.before);
  const surround = useApp((s) => s.surroundEdit);
  const ctl = useApp((s) => s.ctl);
  const { w: W, h: H } = useWindowSize();
  const frame = frames[active];
  const F = fmt(roll);
  const availH = H - 44 - 214 - 40;
  const w = Math.max(100, Math.floor(Math.min(W - 64, availH * F.ar)));
  const lk = useMemo(() => ({ ...look(roll, frame, before, extraLook(ctl)), opacity: 1 }), [roll, frame, before, ctl]);
  return (
    <div
      data-component="LightTable"
      className="relative flex min-h-0 flex-1 items-center justify-center overflow-hidden"
      style={{ background: SURROUND_BG[surround] }}
    >
      {before && <BeforeBadge className="absolute top-3 left-4" />}
      <Frame
        src={photoUrl(roll, frame, true)}
        look={lk}
        width={w}
        height={Math.round(w / F.ar)}
        style={{ transform: frameTransform(ctl), outline: 'none' }}
      />
    </div>
  );
}
