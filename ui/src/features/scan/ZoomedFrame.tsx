// Edit's frame at its zoom (FR-VIEW-03): the detail preview; over it, while
// the whole frame is on screen, the frame at the device pixels it covers (the
// GPU draws its own), and zoomed in, unless the detail has twice the pixels
// the screen shows, full-resolution tiles as they come; the clipping warnings
// (FR-VIEW-04); the zoom control and, when it's larger than the light table,
// the navigator. A drag pans it.
import { useEffect, useMemo, useRef, useState, type MouseEvent } from 'react';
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
import { Frame } from '../../ui';
import { ClipOverlay } from './ClipOverlay';
import { RegionTool } from './RegionTool';
import { ZoomNavigator } from './ZoomNavigator';
import { GpuFrame } from './GpuFrame';
import { ownAhead } from './ownAhead';

const app = () => useApp.getState();

/** A tile by where it lies at its scale: the same while the view pans. */
const tileKey = (r: Crop, scale: number) => `${r.x.toFixed(5)},${r.y.toFixed(5)}@${scale}`;

interface ZoomControlProps {
  zoom: Zoom;
  text: string;
  /** How far the full-resolution tiles have come: "DETAIL 40%", "FULL RESOLUTION". */
  load: string;
}

function ZoomControl({ zoom, text, load }: ZoomControlProps) {
  const button = (label: string, command: CommandId, title: string, on?: boolean) => (
    <button
      type="button"
      title={`${title} · ${keyLabel(command)}`}
      onClick={() => runCommand(command)}
      className={cn(
        'h-[22px] rounded-badge text-[11px]',
        on === undefined ? 'w-[22px] text-fg-secondary' : 'px-2 text-fg',
        on && 'bg-selected',
      )}
    >
      {label}
    </button>
  );
  return (
    <div
      data-component="ZoomControl"
      onMouseDown={(e) => e.stopPropagation()}
      className="absolute bottom-3 left-[14px] z-[4] flex items-center gap-0.5 rounded-control border border-line bg-app p-0.5 font-mono text-[11px] font-medium"
    >
      {button('FIT', 'view.zoomFit', 'Zoom to fit', zoom === 'fit')}
      {button('100%', 'view.zoom100', '100%', zoom === 1)}
      {button('−', 'view.zoomOut', 'Zoom out')}
      <span className="min-w-[74px] text-center text-fg tabular-nums">{text}</span>
      {button('+', 'view.zoomIn', 'Zoom in')}
      <span className="px-2 tracking-[.06em] text-fg-tertiary">{load}</span>
    </div>
  );
}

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
  // The GPU draws the frame where previews are on it and the backend sends what it needs.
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
  // The frame's box, and each tile's in it, on whole device pixels: neighbouring tiles meet without a seam, and
  // each is asked for at exactly the pixels it covers, so it shows one to one (or, zoomed past 100%, at most the
  // frame's own). Tiles are laid out on the frame's own size at the zoom, not its box's: at 100% a 512 px tile
  // then covers 512 device pixels, where the box's width can be a pixel off the frame's.
  const { x, y } = frameBox(view, dpr);
  const tileBox = (rect: Crop) => ({
    tx: deviceSpan(rect.x * view.w, (rect.x + rect.w) * view.w, dpr),
    ty: deviceSpan(rect.y * view.h, (rect.y + rect.h) * view.h, dpr),
  });
  // The detail's pixels per output pixel.
  const density = layout && detailWidth ? detailWidth / output.w : null;
  const rev = frame.rev;

  // On the CPU, the whole frame on screen is a picture at the device pixels it covers (SPEC §9.4), asked for once
  // what it's made from (the frame, its density, its pixels) has stayed the same for 150 ms, then at every
  // revision: the engine keeps its density, so a correction re-runs stages 6–10 only, and until it has come the
  // one on show stays. Its before (`\`) is another picture, asked for at once: its density is kept too. The GPU
  // draws its own (GpuFrame).
  const ownShape = !onGpu && layout && !view.overflows ? `${frame.id}|${frame.density}|${x.px}x${y.px}` : null;
  const settledShape = useSettled(ownShape, SETTLE_MS);
  const ownKey = ownShape !== null && settledShape === ownShape ? `${ownShape}|${before ?? ''}` : null;
  const own = ownKey ? backend().previews.frame(frameRef, rev, { w: x.px, h: y.px }, before) : null;
  // The last one shown. While it covers the detail, the detail keeps its revision: asked for again at every
  // correction, it would only slow the picture on show.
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
  // Zoomed in past the preview, tiles are asked for at each revision.
  // Otherwise once the frame settles: stepping, they'd only queue up. The
  // whole frame on screen is never tiled: it's a picture at its own size, or
  // the GPU's draw from a sharp density.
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
  // A set shows only once it has all come, never tile by tile: until then
  // the last whole set stays, for as long as the view is tiled at all.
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
  // A pinch zooms and two fingers pan, as the keys do: on the photo, once the frame's size is known.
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
      {onPhoto && <ZoomControl zoom={zoom} text={layout ? zoomText(zoom, view) : 'FIT'} load={load} />}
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
