import { formatEv } from '../../domain/exposure';
import { stateLabel } from '../../domain/states';
import { correctionsText } from '../../domain/steps';
import { useContext } from 'react';
import { SURROUNDS } from '../../domain/types';
import { useApp } from '../../store/app';
import { useActive, useActiveHistogram, useFrame, useOpen } from '../../store/hooks';
import { underTable } from '../../store/zoom';
import { ZoomSlot } from './zoomSlot';

/** With the sidebar hidden, the frame's readout under the light table, on its surround, never on the picture (§10.2). */
export function FrameLine() {
  const shown = useApp((s) => underTable(s) === 'frame');
  const surround = useApp((s) => s.surroundEdit);
  const frame = useFrame(useActive().id);
  const film = useOpen()?.variant.meta.filmType ?? 'c41';
  const { hist, verdict, rendered } = useActiveHistogram();
  const { setSlot } = useContext(ZoomSlot);
  if (!shown || !frame) return null;
  const text = [
    `FRAME ${frame.index}`,
    stateLabel(frame.edit),
    correctionsText(film, frame.steps),
    `EV ${rendered ? formatEv(hist.ev) : '—'}`,
    verdict.word,
  ]
    .filter(Boolean)
    .join('  ·  ');
  return (
    <div
      data-component="FrameLine"
      className="flex h-frame-line min-w-0 flex-none items-start overflow-hidden px-4.5"
      // The outline is the text's here and the zoom's at the end of the line.
      style={{
        background: SURROUNDS[surround].bg,
        textShadow: '0 0 2px var(--color-on-photo-outline), 0 0 1px var(--color-on-photo-outline)',
      }}
    >
      {/* Neutral, as marks on a photo are: no accent beside the picture. */}
      <span className="min-w-0 truncate font-mono text-small leading-5 font-medium whitespace-pre text-on-photo tabular-nums">
        {text}
      </span>
      <div ref={setSlot} data-on-photo className="ml-auto flex flex-none items-center pl-6 leading-5" />
    </div>
  );
}
