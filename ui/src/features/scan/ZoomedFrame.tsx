// Edit's frame at its zoom (FR-VIEW-03): the detail preview, and over it a picture at its own size or tiles (§9.4).
import { useContext, useEffect, useMemo, useRef, useState, type MouseEvent } from 'react';
import { createPortal } from 'react-dom';
import { backend, type FrameRef, type Picture } from '../../backend';
import type { Crop, FrameView } from '../../backend/contract.gen';
import { shown } from '../../backend/latency';
import { runCommand, type CommandId } from '../../commands';
import { deviceSpan, shownOutput, type Size } from '../../domain/shape';
import { frameBox, tiles, tileScale, zoomText, zoomView, type Zoom } from '../../domain/zoom';
import { keyLabel } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { drag } from '../../lib/drag';
import { SETTLE_MS, useSettled } from '../../lib/settled';
import { listenForTrackpad, type TrackpadCan } from '../../lib/trackpad';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { useBefore } from '../../store/hooks';
import { CapsLabel, Frame } from '../../ui';
import { ClipOverlay } from './ClipOverlay';
import { RegionTool } from './RegionTool';
import { ZoomNavigator } from './ZoomNavigator';
import { GpuFrame } from './GpuFrame';
import { ownAhead } from './ownAhead';
import { ZoomSlot } from './zoomSlot';

const app = () => useApp.getState();

/** A tile by where it lies at its scale: the same while the view pans. */
const tileKey = (r: Crop, scale: number) => `${r.x.toFixed(5)},${r.y.toFixed(5)}@${scale}`;

interface ZoomControlProps {
  zoom: Zoom;
  text: string;
  /** How far the full-resolution tiles have come, where it's drawn with the readout (the frame's line). */
  load: string | null;
  /** On the frame's line, on the surround: in the white of the marks drawn on a photo. */
  onPhoto: boolean;
}

/** The zoom as a readout: − and + step it, and the zoom itself goes from fit to 100% and back, as a double click on the frame does. */
function ZoomControl({ zoom, text, load, onPhoto }: ZoomControlProps) {
  const ink = onPhoto ? 'text-on-photo' : 'text-fg';
  const back =
    zoom === 'fit'
      ? ({ command: 'view.zoom100', title: '100%' } as const)
      : ({ command: 'view.zoomFit', title: 'Zoom to fit' } as const);
  const step = (label: string, command: CommandId, title: string) => (
    <button
      type="button"
      title={`${title} · ${keyLabel(command)}`}
      onClick={() => runCommand(command)}
      className={cn('w-4 flex-none text-center', onPhoto ? 'text-on-photo' : 'text-fg-tertiary hover:text-fg')}
    >
      {label}
    </button>
  );
  return (
    // Drawn in the frame panel, it's still the light table's child: a click on it neither pans nor zooms the frame.
    <div
      data-component="ZoomControl"
      onMouseDown={(e) => e.stopPropagation()}
      onDoubleClick={(e) => e.stopPropagation()}
      className="flex flex-none items-baseline gap-1.5 font-mono text-caption font-medium whitespace-nowrap"
    >
      <CapsLabel as="span" className={cn('mr-1', onPhoto && 'text-on-photo')}>
        ZOOM
      </CapsLabel>
      {step('−', 'view.zoomOut', 'Zoom out')}
      <button
        type="button"
        data-part="zoom"
        title={`${back.title} · ${keyLabel(back.command)}`}
        onClick={() => runCommand(back.command)}
        className={cn('min-w-18.5 text-center tabular-nums', ink)}
      >
        {text}
      </button>
      {step('+', 'view.zoomIn', 'Zoom in')}
      {load && <ZoomLoad load={load} onPhoto={onPhoto} />}
    </div>
  );
}

/** "DETAIL 40%", "FULL RESOLUTION": how far the full-resolution tiles have come. */
const ZoomLoad = ({ load, onPhoto }: { load: string; onPhoto: boolean }) => (
  <span
    data-part="zoom-load"
    className={cn(
      'ml-2 font-mono text-badge font-medium tracking-[.06em] whitespace-nowrap',
      onPhoto ? 'text-on-photo' : 'text-fg-tertiary',
    )}
  >
    {load}
  </span>
);

interface ZoomedFrameProps {
  frame: FrameView;
  frameRef: FrameRef;
  table: Size;
  /** The output's shape before a render has said its size. */
  aspect: number;
}

export function ZoomedFrame({ frame, frameRef, table, aspect }: ZoomedFrameProps) {
  const stored = useApp((s) => s.zoom);
  const centre = useApp((s) => s.centre);
  const mode = useApp((s) => s.mode);
  const clipping = useApp((s) => s.clipping);
  const before = useBefore();
  const { slot, loadSlot } = useContext(ZoomSlot);
  const onGpu = useData((d) => d.preview.gpu) && !!backend().previews.gpu;
  // The detail on show, in pixels, once it has loaded: how sharp it is, and its shape.
  const [drawn, setDrawn] = useState<[number, number] | null>(null);
  const detailWidth = drawn?.[0] ?? null;
  // Each tile's last image shown, which stays until its next one has loaded.
  const [tileShown, setTileShown] = useState<Readonly<Record<string, string>>>({});
  // The last whole set of tiles shown, for the density it was made for: it stays until the next set has all come.
  const [tileSet, setTileSet] = useState<{
    id: string;
    density: string;
    tiles: { key: string; rect: Crop; src: string }[];
  } | null>(null);

  const layout = frame.layout;
  // Zoomed in, the frame's size has to be known: it fits its format until the core knows it.
  const output = shownOutput(
    layout ? { w: layout.outputSize[0], h: layout.outputSize[1] } : { w: aspect, h: 1 },
    drawn,
  );
  const zoom = layout ? stored : 'fit';
  const dpr = window.devicePixelRatio || 1;
  const view = zoomView(zoom, centre, output, table, dpr);
  // Tiles laid out on the frame's size at the zoom, not its box's, which can be a pixel off: each shows one to one.
  const { x, y } = frameBox(view, dpr);
  const tileBox = (rect: Crop) => ({
    tx: deviceSpan(rect.x * view.w, (rect.x + rect.w) * view.w, dpr),
    ty: deviceSpan(rect.y * view.h, (rect.y + rect.h) * view.h, dpr),
  });
  // The detail's pixels per output pixel.
  const density = layout && detailWidth ? detailWidth / output.w : null;
  const rev = frame.rev;

  // On the CPU, the whole frame on screen is a picture at its own size (SPEC §9.4); the GPU draws its own.
  const ownShape = !onGpu && layout && !view.overflows ? `${frame.id}|${frame.density}|${x.px}x${y.px}` : null;
  const settledShape = useSettled(ownShape, SETTLE_MS);
  const ownKey = ownShape !== null && settledShape === ownShape ? `${ownShape}|${before ?? ''}` : null;
  const own = ownKey ? backend().previews.frame(frameRef, rev, { w: x.px, h: y.px }, before) : null;
  // While it covers the detail, the detail keeps its revision: asked for again, it would only slow the picture.
  const [ownShown, setOwnShown] = useState<string | null>(null);
  const [underRev, setUnderRev] = useState(rev);
  if (!(ownKey && ownShown === ownKey) && underRev !== rev) setUnderRev(rev);
  // Once it's on show, the next frame is fetched at its own size (LightTable).
  const ownOnShow = ownKey !== null && ownShown === ownKey;
  useEffect(() => {
    ownAhead.showing(ownOnShow);
    return () => ownAhead.showing(false);
  }, [ownOnShow]);

  const { picture, tile } = useMemo(() => {
    const previews = backend().previews;
    // After a change the tile shows first, then the detail render (NFR-PERF-01, -02).
    const tile = previews.frame(frameRef, underRev, 'tile', before);
    const detail = previews.frame(frameRef, underRev, 'detail', before);
    return { picture: { ...detail, placeholder: tile.src }, tile };
  }, [frameRef, underRev, before]);

  // Tiles at the zoom once it settles: while a pinch goes on, those shown keep their scale, stretched with the view.
  const tileZoom = useSettled(view.zoom, SETTLE_MS);
  const scale = density ? tileScale(tileZoom, density) : null;
  // Past the preview, tiles come at each revision; otherwise once the frame settles, or stepping would queue them.
  const past = zoom !== 'fit' && scale !== null && density !== null && tileZoom > density;
  const settledRev = useSettled(rev, SETTLE_MS);
  const tiling = view.overflows;
  const tiled = !tiling || !(past || settledRev === rev) ? null : scale;
  const tilePictures =
    tiled === null
      ? []
      : tiles(view.visible, output, tiled).map((rect) => {
          const key = tileKey(rect, tiled);
          const { tx, ty } = tileBox(rect);
          const picture: Picture = backend().previews.region(frameRef, rev, rect, { w: tx.px, h: ty.px }, before);
          return { key, rect, picture, done: tileShown[key] === picture.src };
        });
  const done = tilePictures.filter((t) => t.done).length;
  // A set shows only once it has all come: until then the last whole set stays.
  const complete = tilePictures.length > 0 && done === tilePictures.length;
  const setId = complete ? tilePictures.map((t) => `${t.key}=${t.picture.src}`).join(' ') : null;
  if (setId !== null && tileSet?.id !== setId)
    setTileSet({
      id: setId,
      density: frame.density,
      tiles: tilePictures.map((t) => ({ key: t.key, rect: t.rect, src: t.picture.src })),
    });
  const standing = tiling && !complete && tileSet?.density === frame.density ? tileSet.tiles : [];
  const load = !past
    ? ''
    : done < tilePictures.length
      ? `DETAIL ${Math.round((done / tilePictures.length) * 100)}%`
      : scale === 1
        ? 'FULL RESOLUTION'
        : '';

  const onPhoto = !mode || mode.kind === 'neutral';
  const pans = zoom !== 'fit' && view.overflows && !mode;
  // The listeners stay for the frame's life, so a pinch under way survives what it changes.
  const root = useRef<HTMLDivElement>(null);
  const can = useRef<TrackpadCan>({ zooms: false, pans: false });
  useEffect(() => {
    can.current = { zooms: onPhoto && !!layout, pans: zoom !== 'fit' && view.overflows && onPhoto };
  });
  useEffect(() => {
    const el = root.current;
    if (!el) return;
    return listenForTrackpad(el, () => can.current, {
      pinch: (factor, point) => app().pinchAt(factor, point),
      pan: (dx, dy) => app().panBy(dx, dy),
    });
  }, []);
  const pan = (e: MouseEvent) => {
    if (!pans || e.button !== 0) return;
    e.preventDefault();
    let [x, y] = [e.clientX, e.clientY];
    drag((ev) => {
      app().panBy(x - ev.clientX, y - ev.clientY);
      [x, y] = [ev.clientX, ev.clientY];
    });
  };

  return (
    <div
      ref={root}
      data-component="ZoomedFrame"
      className="absolute inset-0"
      onMouseDown={pan}
      onDoubleClick={(e) => {
        if (mode || !layout) return;
        const r = e.currentTarget.getBoundingClientRect();
        app().zoomToggleAt([e.clientX - r.left, e.clientY - r.top]);
      }}
      style={{ cursor: pans ? 'grab' : undefined }}
    >
      <div className="absolute overflow-hidden" style={{ left: x.at, top: y.at, width: x.size, height: y.size }}>
        {onGpu ? (
          <GpuFrame
            frame={frame}
            frameRef={frameRef}
            before={before}
            width={x.size}
            height={y.size}
            placeholder={tile}
            onShown={setDrawn}
            sharp={!view.overflows}
          />
        ) : (
          <Frame
            picture={picture}
            width={x.size}
            height={y.size}
            style={{ outline: 'none' }}
            progressive
            latestRender={frame.stats}
            onShown={(img) => {
              shown(frame.id, 'detail');
              setDrawn([img.naturalWidth, img.naturalHeight]);
            }}
          />
        )}
        {own && (
          <Frame
            key={ownKey}
            // Until it has first loaded it's see-through: what lies under it shows.
            dataRole={ownShown === ownKey ? 'own-size' : 'own-size-loading'}
            picture={own}
            width={x.size}
            height={y.size}
            className="absolute inset-0 bg-transparent"
            style={{ outline: 'none' }}
            onShown={() => {
              shown(frame.id, 'own size');
              setOwnShown(ownKey);
            }}
          />
        )}
        {standing.map(({ key, rect, src }) => {
          const { tx, ty } = tileBox(rect);
          return (
            <Frame
              key={`shown:${key}`}
              dataRole="full-res"
              picture={{ src }}
              width={tx.size}
              height={ty.size}
              className="absolute bg-transparent"
              style={{ left: tx.at, top: ty.at, outline: 'none' }}
            />
          );
        })}
        {tilePictures.map(({ key, rect, picture: p }) => {
          const { tx, ty } = tileBox(rect);
          return (
            <Frame
              key={key}
              dataRole={complete ? 'full-res' : 'full-res-loading'}
              picture={p}
              width={tx.size}
              height={ty.size}
              className="absolute bg-transparent"
              style={{ left: tx.at, top: ty.at, outline: 'none', opacity: complete ? 1 : 0 }}
              onShown={(img) => setTileShown((s) => ({ ...s, [key]: img.getAttribute('src') ?? '' }))}
            />
          );
        })}
        {clipping && !before && onPhoto && (
          <ClipOverlay
            highlights={backend().previews.clipMask(frameRef, rev, 'highlights')}
            shadows={backend().previews.clipMask(frameRef, rev, 'shadows')}
          />
        )}
        {mode?.kind === 'neutral' && <RegionTool region={mode.region} onSet={(r, run) => app().setRegion(r, run)} />}
      </div>
      {onPhoto &&
        slot &&
        createPortal(
          <ZoomControl
            zoom={zoom}
            text={layout ? zoomText(zoom, view) : 'FIT'}
            load={loadSlot ? null : load}
            onPhoto={slot.dataset.onPhoto !== undefined}
          />,
          slot,
        )}
      {onPhoto && loadSlot && load && createPortal(<ZoomLoad load={load} onPhoto={false} />, loadSlot)}
      {onPhoto && zoom !== 'fit' && view.overflows && (
        <ZoomNavigator
          picture={tile}
          aspect={output.w / output.h}
          visible={view.visible}
          onCentre={(c) => app().setCentre(c)}
          latestRender={frame.stats}
        />
      )}
    </div>
  );
}
