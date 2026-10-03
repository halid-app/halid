import { useEffect, useMemo } from 'react';
import { backend, type FrameRef } from '../../backend';
import { shown } from '../../backend/latency';
import { runCommand } from '../../commands';
import { fmt } from '../../domain/formats';
import { zoomOrigin } from '../../domain/region';
import { useWindowSize } from '../../hooks/useWindowSize';
import { keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import { useActive, useCurRoll, useFrame, useOpen } from '../../store/hooks';
import { BeforeBadge, Frame } from '../atoms';
import { RegionTool } from '../molecules/RegionTool';
import { SURROUND_BG } from './surround';

const HEADER = 44;
const HINT_LINE = 32;
const MODE_BAR = 44;
/** Room round the photo: 24px each side, 14px above and below. */
const PAD = { x: 48, y: 28 };

/** The light table's size: the window less the header, hint line, sidebar and mode bar. */
function useTableSize() {
  const { w, h } = useWindowSize();
  const sidebar = useApp((s) => (s.sidebar.hidden ? 0 : s.sidebar.width));
  const sampling = useApp((s) => !!s.sampling);
  return {
    w: Math.max(100, w - sidebar - PAD.x),
    h: Math.max(100, h - HEADER - HINT_LINE - (sampling ? MODE_BAR : 0) - PAD.y),
  };
}

/** The largest box of this aspect that fits. */
const fit = (aspect: number, room: { w: number; h: number }) => {
  const w = Math.max(100, Math.floor(Math.min(room.w, room.h * aspect)));
  return { w, h: Math.round(w / aspect) };
};

/** The base eyedropper's view: the whole capture, the frame's corners dashed on it, zoomed on the rectangle. */
function CaptureView({ frameRef, rev }: { frameRef: FrameRef; rev: number }) {
  const sampling = useApp((s) => s.sampling);
  const frame = useFrame(frameRef.frame);
  const room = useTableSize();
  const layout = frame?.layout;
  const [cw, ch] = layout?.captureSize ?? [3, 2];
  const box = fit(cw / ch, room);
  const view = sampling?.negative === false ? 'capture' : 'negative';
  const picture = useMemo(() => backend().previews.frame(frameRef, rev, 'detail', false, view), [frameRef, rev, view]);
  if (!sampling) return null;
  const zoom = sampling.zoom;
  const [ox, oy] = zoomOrigin(sampling.region, zoom);
  const quad = layout?.corners;
  return (
    <div data-component="CaptureView" className="relative overflow-hidden" style={{ width: box.w, height: box.h }}>
      <div
        className="absolute"
        style={{ width: box.w * zoom, height: box.h * zoom, left: -ox * box.w * zoom, top: -oy * box.h * zoom }}
      >
        <Frame picture={picture} width={box.w * zoom} height={box.h * zoom} className="bg-capture-holder" />
        {quad && (
          <svg viewBox="0 0 1 1" preserveAspectRatio="none" className="pointer-events-none absolute inset-0 size-full">
            <polygon
              points={quad.map((p) => p.join(',')).join(' ')}
              fill="none"
              stroke="var(--color-on-photo)"
              strokeWidth={1}
              strokeDasharray="4 3"
              vectorEffect="non-scaling-stroke"
            />
          </svg>
        )}
        <RegionTool region={sampling.region} onSet={(r) => useApp.getState().setRegion(r)} />
      </div>
    </div>
  );
}

/** Edit: the frame as large as possible, directly on the Edit surround. */
export function LightTable() {
  const roll = useCurRoll();
  const open = useOpen();
  const { id, index } = useActive();
  const frame = useFrame(id);
  const next = useFrame(open?.frameIds[index + 1]);
  const before = useApp((s) => s.before);
  const surround = useApp((s) => s.surroundEdit);
  const sampling = useApp((s) => s.sampling);
  const hidden = useApp((s) => s.sidebar.hidden);
  const room = useTableSize();
  const scan = open?.scan.id;
  const variant = open?.variant.meta.id;
  const ref = useMemo(
    () => (scan && variant && frame ? { scan, variant, frame: frame.id, index: frame.index } : null),
    [scan, variant, frame],
  );
  const picture = useMemo(() => {
    if (!ref || !frame) return { src: '' };
    const previews = backend().previews;
    // After a change the tile shows first, then the detail render (NFR-PERF-01, -02).
    const tile = previews.frame(ref, frame.rev, 'tile', before);
    const detail = previews.frame(ref, frame.rev, 'detail', before);
    return { ...detail, placeholder: tile.src };
  }, [ref, frame, before]);
  // The next frame's detail, ahead of time.
  useEffect(() => {
    if (!scan || !variant || !next) return;
    const nextRef = { scan, variant, frame: next.id, index: next.index };
    const src = backend().previews.frame(nextRef, next.rev, 'detail', false).src;
    if (src) new Image().src = src;
  }, [scan, variant, next]);
  if (!roll || !frame || !ref) return null;
  // The output's shape, once a render has said; the format's until then.
  const [ow, oh] = frame.layout?.outputSize ?? [fmt(roll.format).ar, 1];
  const box = fit(ow / oh, room);
  return (
    <div
      data-component="LightTable"
      className="relative flex min-h-0 min-w-0 flex-1 items-center justify-center overflow-hidden"
      style={{ background: SURROUND_BG[surround] }}
    >
      {before && <BeforeBadge className="absolute top-3 left-4" />}
      {hidden && (
        <button
          type="button"
          onClick={() => runCommand('edit.toggleSidebar')}
          className="absolute top-3 right-4 z-[5] h-[22px] rounded-control border border-line-strong bg-app px-2 font-mono text-[10px] font-semibold tracking-[.12em] text-fg-tertiary hover:text-fg"
        >
          SIDEBAR · {keyLabel('edit.toggleSidebar')}
        </button>
      )}
      {sampling?.kind === 'base' ? (
        <CaptureView frameRef={ref} rev={frame.rev} />
      ) : (
        <div className="relative" style={{ width: box.w, height: box.h }}>
          <Frame
            picture={picture}
            width={box.w}
            height={box.h}
            style={{ outline: 'none' }}
            onShown={() => shown(frame.id, 'detail')}
          />
          {sampling?.kind === 'neutral' && (
            <RegionTool region={sampling.region} onSet={(r) => useApp.getState().setRegion(r)} />
          )}
        </div>
      )}
    </div>
  );
}
