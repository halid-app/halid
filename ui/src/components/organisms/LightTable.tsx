import { useEffect, useMemo } from 'react';
import { backend, type FrameRef, type PreviewView } from '../../backend';
import type { FrameView } from '../../backend/contract.gen';
import { shown } from '../../backend/latency';
import { runCommand } from '../../commands';
import { cropReadout } from '../../domain/crop';
import { fmt } from '../../domain/formats';
import { zoomOrigin } from '../../domain/region';
import { useWindowSize } from '../../hooks/useWindowSize';
import { keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import { useActive, useCurRoll, useFrame, useOpen } from '../../store/hooks';
import { BeforeBadge, Frame } from '../atoms';
import { CornersOverlay } from '../molecules/CornersOverlay';
import { CropOverlay } from '../molecules/CropOverlay';
import { RegionTool } from '../molecules/RegionTool';
import { SURROUND_BG } from './surround';

const HEADER = 44;
const HINT_LINE = 32;
const MODE_BAR = 44;
/** Crop mode's readout, over the frame view. */
const READOUT = 40;
/** Room round the photo: 24px each side, 14px above and below. */
const PAD = { x: 48, y: 28 };

const app = () => useApp.getState();

/** The light table's size: the window less the header, hint line, sidebar and mode bar. */
function useTableSize() {
  const { w, h } = useWindowSize();
  const sidebar = useApp((s) => (s.sidebar.hidden ? 0 : s.sidebar.width));
  const mode = useApp((s) => !!s.mode);
  return {
    w: Math.max(100, w - sidebar - PAD.x),
    h: Math.max(100, h - HEADER - HINT_LINE - (mode ? MODE_BAR : 0) - PAD.y),
  };
}

/** The largest box of this aspect that fits. */
const fit = (aspect: number, room: { w: number; h: number }) => {
  const w = Math.max(100, Math.floor(Math.min(room.w, room.h * aspect)));
  return { w, h: Math.round(w / aspect) };
};

/** A preview of the frame in one of its views, at detail size. */
const usePreview = (ref: FrameRef, rev: number, view: PreviewView) =>
  useMemo(() => backend().previews.frame(ref, rev, 'detail', false, view), [ref, rev, view]);

/**
 * The whole capture, for the base eyedropper and the frame's corners: the
 * negative (or converted, `N`), zoomed on the eyedropper's rectangle.
 */
function CaptureView({ frame, frameRef }: { frame: FrameView; frameRef: FrameRef }) {
  const mode = useApp((s) => s.mode);
  const room = useTableSize();
  const layout = frame.layout;
  const [cw, ch] = layout?.captureSize ?? [3, 2];
  const box = fit(cw / ch, room);
  const negative = mode?.kind === 'base' || mode?.kind === 'corners' ? mode.negative : true;
  const picture = usePreview(frameRef, frame.rev, negative ? 'negative' : 'capture');
  if (mode?.kind !== 'base' && mode?.kind !== 'corners') return null;
  const zoom = mode.kind === 'base' ? mode.zoom : 1;
  const [ox, oy] = mode.kind === 'base' ? zoomOrigin(mode.region, zoom) : [0, 0];
  const size = { w: box.w * zoom, h: box.h * zoom };
  return (
    <div data-component="CaptureView" className="relative overflow-hidden" style={{ width: box.w, height: box.h }}>
      <div className="absolute" style={{ ...size, left: -ox * size.w, top: -oy * size.h }}>
        <Frame picture={picture} width={size.w} height={size.h} className="bg-capture-holder" />
        {mode.kind === 'base' ? (
          <>
            {layout && (
              <svg
                viewBox="0 0 1 1"
                preserveAspectRatio="none"
                className="pointer-events-none absolute inset-0 size-full"
              >
                <polygon
                  points={layout.corners.map((p) => p.join(',')).join(' ')}
                  fill="none"
                  stroke="var(--color-on-photo)"
                  strokeWidth={1}
                  strokeDasharray="4 3"
                  vectorEffect="non-scaling-stroke"
                />
              </svg>
            )}
            <RegionTool region={mode.region} onSet={(r) => app().setRegion(r)} />
          </>
        ) : mode.kind === 'corners' ? (
          <CornersOverlay
            quad={mode.draft}
            selected={mode.selected}
            picture={picture}
            size={size}
            onCorner={(i, p) => app().setCorner(i, p)}
          />
        ) : null}
      </div>
    </div>
  );
}

/** Crop mode: the straightened frame, uncropped, with the box over it and its size above. */
function CropView({ frame, frameRef }: { frame: FrameView; frameRef: FrameRef }) {
  const mode = useApp((s) => s.mode);
  const room = useTableSize();
  const picture = usePreview(frameRef, frame.rev, 'frame');
  const layout = frame.layout;
  if (mode?.kind !== 'crop' || !layout) return null;
  const size = layout.frameSize;
  // Room round the box for its handles, and above it for the readout.
  const box = fit(size[0] / size[1], { w: room.w - 32, h: room.h - READOUT });
  return (
    <>
      <div
        data-component="CropReadout"
        className="absolute top-3 left-1/2 z-[3] h-[22px] -translate-x-1/2 rounded-control border border-line-strong bg-app px-2.5 font-mono text-small leading-5 font-medium whitespace-nowrap text-fg tabular-nums"
      >
        {cropReadout(mode.draft, size, Number(frame.controls.straighten ?? 0))}
      </div>
      <div className="relative overflow-hidden" style={{ width: box.w, height: box.h, marginTop: READOUT }}>
        <Frame picture={picture} width={box.w} height={box.h} />
        <CropOverlay draft={mode.draft} size={size} onSet={(c) => app().setCropDraft(c)} />
      </div>
    </>
  );
}

/** Edit: the frame as large as possible, directly on the Edit surround, or the view a mode works in. */
export function LightTable() {
  const roll = useCurRoll();
  const open = useOpen();
  const { id, index } = useActive();
  const frame = useFrame(id);
  const next = useFrame(open?.frameIds[index + 1]);
  const before = useApp((s) => s.before);
  const surround = useApp((s) => s.surroundEdit);
  const mode = useApp((s) => s.mode);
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
  const kind = mode?.kind;
  return (
    <div
      data-component="LightTable"
      className="relative flex min-h-0 min-w-0 flex-1 items-center justify-center overflow-hidden"
      style={{ background: SURROUND_BG[surround] }}
    >
      {before && !kind && <BeforeBadge className="absolute top-3 left-4" />}
      {hidden && (
        <button
          type="button"
          onClick={() => runCommand('edit.toggleSidebar')}
          className="absolute top-3 right-4 z-[5] h-[22px] rounded-control border border-line-strong bg-app px-2 font-mono text-[10px] font-semibold tracking-[.12em] text-fg-tertiary hover:text-fg"
        >
          SIDEBAR · {keyLabel('edit.toggleSidebar')}
        </button>
      )}
      {kind === 'base' || kind === 'corners' ? (
        <CaptureView frame={frame} frameRef={ref} />
      ) : kind === 'crop' ? (
        <CropView frame={frame} frameRef={ref} />
      ) : (
        <div className="relative" style={{ width: box.w, height: box.h }}>
          <Frame
            picture={picture}
            width={box.w}
            height={box.h}
            style={{ outline: 'none' }}
            onShown={() => shown(frame.id, 'detail')}
          />
          {mode?.kind === 'neutral' && <RegionTool region={mode.region} onSet={(r) => app().setRegion(r)} />}
        </div>
      )}
    </div>
  );
}
