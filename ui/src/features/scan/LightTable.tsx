import { useEffect, useEffectEvent, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { backend, type FrameRef, type PreviewView } from '../../backend';
import type { Crop, FrameView } from '../../backend/contract.gen';
import { runCommand } from '../../commands';
import { cropReadout } from '../../domain/crop';
import { fmt } from '../../domain/formats';
import { inSight, type Rect } from '../../domain/loupe';
import { handleAt } from '../../domain/corners';
import { inView, zoomOrigin } from '../../domain/region';
import { SURROUNDS } from '../../domain/types';
import { boxPixels, type Size } from '../../domain/shape';
import { frameBox, roomOf, zoomView } from '../../domain/zoom';
import { gpuFrame } from '../../gpu/frame';
import { useWindowSize } from '../../hooks/useWindowSize';
import { keyLabel } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { useActive, useBefore, useCurRoll, useFrame, useOpen } from '../../store/hooks';
import { tableSize } from '../../store/zoom';
import { BeforeBadge, Frame } from '../../ui';
import { CaptureRegion } from './CaptureRegion';
import { CornersOverlay } from './CornersOverlay';
import { CropOverlay } from './CropOverlay';
import { ownAhead } from './ownAhead';
import { RegionTool } from './RegionTool';
import { ZoomedFrame } from './ZoomedFrame';

/** Crop mode's readout, over the frame view. */
const READOUT = 40;

const app = () => useApp.getState();

/** The light table's size, as the window lays it out. */
function useTableSize() {
  const win = useWindowSize();
  const sidebar = useApp((s) => (s.sidebar.hidden ? 0 : s.sidebar.width));
  const mode = useApp((s) => !!s.mode);
  return useMemo(() => tableSize(sidebar, mode, win), [sidebar, mode, win]);
}

/** The largest box of this aspect that fits. */
const fit = (aspect: number, room: { w: number; h: number }) => {
  const w = Math.max(100, Math.floor(Math.min(room.w, room.h * aspect)));
  return { w, h: Math.round(w / aspect) };
};

/** A preview of the frame in one of its views, at the device pixels of its box `w` × `h` CSS pixels (SPEC §9.4). */
function usePreview(ref: FrameRef, rev: number, view: PreviewView, w: number, h: number) {
  const dpr = window.devicePixelRatio || 1;
  const [pw, ph] = [Math.round(w * dpr), Math.round(h * dpr)];
  return useMemo(() => backend().previews.frame(ref, rev, { w: pw, h: ph }, null, view), [ref, rev, view, pw, ph]);
}

/**
 * The whole capture, for the base eyedropper and the frame's corners: the
 * negative (or converted, `N`), zoomed on the eyedropper's rectangle.
 * `controls` are the light table's own, over it, in the table's pixels.
 */
function CaptureView({ frame, frameRef, controls }: { frame: FrameView; frameRef: FrameRef; controls: Rect[] }) {
  const mode = useApp((s) => s.mode);
  const table = useTableSize();
  const room = roomOf(table);
  const layout = frame.layout;
  const [cw, ch] = layout?.captureSize ?? [3, 2];
  const box = fit(cw / ch, room);
  const negative = mode?.kind === 'base' || mode?.kind === 'corners' ? mode.negative : true;
  // At the box's pixels unzoomed: a zoom (up to 8×) enlarges it, where the whole capture at its zoom would be the
  // RAW's full resolution at every step. The corners' zoom lays the part in sight from there over it.
  const view = negative ? 'negative' : 'capture';
  const picture = usePreview(frameRef, frame.rev, view, box.w, box.h);
  const region = (rect: Crop, px: Size) => backend().previews.region(frameRef, frame.rev, rect, px, null, view);
  // The corners' zoomed view, kept from one render to the next.
  const [kept, setKept] = useState<{ zoom: number; origin: [number, number] } | null>(null);
  // From the capture's top left, where the light table starts: measured, as the table lays the capture out.
  const self = useRef<HTMLDivElement>(null);
  const [[tx, ty], setTableAt] = useState<[number, number]>([0, 0]);
  useLayoutEffect(() => {
    const el = self.current;
    const at = el?.offsetParent?.getBoundingClientRect();
    if (!el || !at) return;
    const own = el.getBoundingClientRect();
    setTableAt([at.left - own.left, at.top - own.top]);
  }, [box.w, box.h, table.w, table.h]);
  if (mode?.kind !== 'base' && mode?.kind !== 'corners') return null;
  const zoom = mode.zoom;
  const size = { w: box.w * zoom, h: box.h * zoom };
  // Zoomed on the eyedropper's rectangle; or on the selected corner or side, then moving only as far as keeps it
  // in sight, so it holds still under a handle the mouse drags.
  let origin = zoomOrigin(mode.kind === 'base' ? mode.region : null, zoom);
  if (mode.kind === 'corners') {
    const [x, y] = handleAt(mode.draft, mode.selected);
    origin = kept?.zoom === zoom ? inView(kept.origin, [x, y], zoom) : zoomOrigin({ x, y, w: 0, h: 0 }, zoom);
    if (kept?.zoom !== zoom || kept.origin.some((v, i) => v !== origin[i])) setKept({ zoom, origin });
  }
  const [ox, oy] = origin;
  // Zoomed on the corners, the part in sight from the capture's full resolution once it settles (FR-GEO-10).
  const sharp =
    mode.kind === 'corners' && zoom > 1
      ? inSight([ox + 0.5 / zoom, oy + 0.5 / zoom], size, box, window.devicePixelRatio || 1)
      : null;
  return (
    <div
      ref={self}
      data-component="CaptureView"
      // A zoom is clipped; unzoomed, the corners' loupe may sit anywhere on the light table.
      className={cn('relative', zoom > 1 && 'overflow-hidden')}
      style={{ width: box.w, height: box.h }}
    >
      <div className="absolute" style={{ ...size, left: -ox * size.w, top: -oy * size.h }}>
        <Frame picture={picture} width={size.w} height={size.h} className="bg-capture-holder" />
        <CaptureRegion part={sharp} size={size} region={region} dataRole="zoom-full-res" />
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
            <RegionTool region={mode.region} onSet={(r, run) => app().setRegion(r, run)} />
          </>
        ) : mode.kind === 'corners' ? (
          <CornersOverlay
            quad={mode.draft}
            selected={mode.selected}
            edges={layout?.edges ?? [[], [], [], []]}
            capture={[cw, ch]}
            picture={picture}
            region={region}
            size={size}
            // Zoomed, the zoom is the loupe.
            room={zoom > 1 ? null : { x: tx, y: ty, w: table.w, h: table.h }}
            controls={controls.map((c) => ({ ...c, x: c.x + tx, y: c.y + ty }))}
            onCorner={(i, p, run) => app().setCorner(i, p, run)}
            onSide={(k, quad, run) => app().setSide(k, quad, run)}
            onDrop={(run, tolerance) => void app().dropHandle(run, tolerance)}
          />
        ) : null}
      </div>
    </div>
  );
}

/** Crop mode: the straightened frame, uncropped, with the box over it and its size above. */
function CropView({ frame, frameRef }: { frame: FrameView; frameRef: FrameRef }) {
  const mode = useApp((s) => s.mode);
  const room = roomOf(useTableSize());
  const layout = frame.layout;
  const size = layout?.frameSize ?? [3, 2];
  // Room round the box for its handles, and above it for the readout.
  const box = fit(size[0] / size[1], { w: room.w - 32, h: room.h - READOUT });
  const picture = usePreview(frameRef, frame.rev, 'frame', box.w, box.h);
  if (mode?.kind !== 'crop' || !layout) return null;
  return (
    <>
      <div
        data-component="CropReadout"
        className="absolute top-3 left-1/2 z-[3] h-5.5 -translate-x-1/2 rounded-control border border-line-strong bg-app px-2.5 font-mono text-small leading-5 font-medium whitespace-nowrap text-fg tabular-nums"
      >
        {cropReadout(mode.draft, size, Number(frame.controls.straighten ?? 0))}
      </div>
      <div className="relative overflow-hidden" style={{ width: box.w, height: box.h, marginTop: READOUT }}>
        <Frame picture={picture} width={box.w} height={box.h} />
        <CropOverlay draft={mode.draft} size={size} onSet={(c, hold, run) => app().setCropDraft(c, hold, run)} />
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
  const before = useBefore();
  const surround = useApp((s) => s.surroundEdit);
  const mode = useApp((s) => s.mode);
  const hidden = useApp((s) => s.sidebar.hidden);
  const table = useTableSize();
  // The SIDEBAR button, where it's drawn over the view: the corners' loupe keeps off it.
  const sidebarButton = useRef<HTMLButtonElement>(null);
  const [controls, setControls] = useState<Rect[]>([]);
  useLayoutEffect(() => {
    const el = sidebarButton.current;
    setControls(el?.offsetWidth ? [{ x: el.offsetLeft, y: el.offsetTop, w: el.offsetWidth, h: el.offsetHeight }] : []);
  }, [hidden, table]);
  const scan = open?.scan.id;
  const variant = open?.variant.meta.id;
  const ref = useMemo(
    () => (scan && variant && frame ? { scan, variant, frame: frame.id, index: frame.index } : null),
    [scan, variant, frame],
  );
  // The next frame's detail, or on the GPU its density, ahead of time; at
  // fit, its sharp density too (§9.4), at the zoom it will fit at, or on the
  // CPU the frame at its own size there.
  const onGpu = useData((d) => d.preview.gpu) && !!backend().previews.gpu;
  const atFit = useApp((s) => s.zoom === 'fit');
  const nextOutput = next?.layout?.outputSize;
  const dpr = window.devicePixelRatio || 1;
  const nextView =
    atFit && nextOutput ? zoomView('fit', [0.5, 0.5], { w: nextOutput[0], h: nextOutput[1] }, table, dpr) : null;
  // The next frame at fit: the zoom it fits at, and the device pixels it will be shown at (ZoomedFrame's box).
  const nextFit =
    nextView && nextOutput
      ? { zoom: nextView.zoom, output: nextOutput[0], px: boxPixels(frameBox(nextView, dpr)) }
      : null;
  const nextFitKey = nextFit && `${nextFit.zoom}|${nextFit.px.w}x${nextFit.px.h}`;
  const fetchNext = useEffectEvent(() => {
    if (!scan || !variant || !next) return;
    const nextRef = { scan, variant, frame: next.id, index: next.index };
    if (onGpu) return gpuFrame().prefetch(nextRef, next.density, nextFit);
    const src = backend().previews.frame(nextRef, next.rev, 'detail', null).src;
    if (src) new Image().src = src;
    ownAhead.prefetch(nextFit && { ref: nextRef, rev: next.rev, px: nextFit.px });
  });
  useEffect(() => fetchNext(), [scan, variant, next, onGpu, nextFitKey]);
  if (!roll || !frame || !ref) return null;
  const kind = mode?.kind;
  return (
    <div
      data-component="LightTable"
      className="relative flex min-h-0 min-w-0 flex-1 items-center justify-center overflow-hidden"
      style={{ background: SURROUNDS[surround].bg }}
    >
      {before && !kind && <BeforeBadge shows={before} className="absolute top-3 left-4 z-[5]" />}
      {hidden && (
        <button
          ref={sidebarButton}
          type="button"
          onClick={() => runCommand('edit.toggleSidebar')}
          className="absolute top-3 right-4 z-[5] h-5.5 rounded-control border border-line-strong bg-app px-2 font-mono text-micro font-semibold tracking-[.12em] text-fg-tertiary hover:text-fg"
        >
          SIDEBAR · {keyLabel('edit.toggleSidebar')}
        </button>
      )}
      {kind === 'base' || kind === 'corners' ? (
        <CaptureView frame={frame} frameRef={ref} controls={controls} />
      ) : kind === 'crop' ? (
        <CropView frame={frame} frameRef={ref} />
      ) : (
        // The frame keeps nothing of another's: how sharp its detail is, its tiles.
        <ZoomedFrame key={frame.id} frame={frame} frameRef={ref} table={table} aspect={fmt(roll.format).ar} />
      )}
    </div>
  );
}
