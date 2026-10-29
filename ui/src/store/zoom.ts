// Edit's zoom and pan (FR-VIEW-03), a slice of the app store: how far in,
// and where the view's centre is on the frame, normalised to its output so
// it holds when the window changes. The light table's size comes from the
// window, as the light table lays itself out.
import type { Size } from '../domain/shape';
import { centreKeeping, doubleClicked, pinched, stepZoom, zoomView, type Zoom, type ZoomView } from '../domain/zoom';
import tokens from '../styles/design-tokens.json';
import { clampIndex } from '../lib/lists';
import { useData } from './data';
import type { SliceHost } from './slice';

const { header, hintLine, modeBar } = tokens.size;

/** The light table's size: the window less the header, hint line, sidebar and mode bar. */
export function tableSize(
  sidebar: number,
  mode: boolean,
  win: Size = { w: window.innerWidth, h: window.innerHeight },
): Size {
  return { w: Math.max(100, win.w - sidebar), h: Math.max(100, win.h - header - hintLine - (mode ? modeBar : 0)) };
}

export interface ZoomState {
  /** Edit's zoom (FR-VIEW-03): fit or a scale. */
  zoom: Zoom;
  /** The view's centre on the frame, normalised to its output. */
  centre: [number, number];
}

/** The whole frame in view. */
export const initialZoom = (): ZoomState => ({ zoom: 'fit', centre: [0.5, 0.5] });

export interface ZoomActions {
  setZoom(zoom: Zoom): void;
  /** `Ctrl =` / `Ctrl −`: the next step in or out. */
  zoomStep(inwards: boolean): void;
  /** Alt+arrows, or a drag: move the view by CSS pixels. */
  panBy(dx: number, dy: number): void;
  /** The navigator: the view centred on this point of the frame. */
  setCentre(centre: [number, number]): void;
  /** A double click at a point of the light table (CSS pixels): fit to 100% there, or back to fit. */
  zoomToggleAt(point: [number, number]): void;
  /** A pinch by `factor` about a point of the light table, the point staying put. */
  pinchAt(factor: number, point: [number, number]): void;
}

/** What the zoom needs from the app store it lives in. */
export type ZoomHost = SliceHost<
  ZoomState & { sidebar: { width: number; hidden: boolean }; mode: unknown; active: number },
  Partial<ZoomState>
>;

/** The active frame's output size in pixels, once a render has said. */
function output(active: number): Size | null {
  const d = useData.getState();
  const id = d.open?.frameIds[clampIndex(active, d.open.frameIds.length)];
  const size = id ? d.frames[id]?.layout?.outputSize : undefined;
  return size ? { w: size[0], h: size[1] } : null;
}

export function zoomActions(host: ZoomHost): ZoomActions {
  const table = () => {
    const s = host.state();
    return tableSize(s.sidebar.hidden ? 0 : s.sidebar.width, !!s.mode);
  };
  /** The active frame at this zoom and centre, as the light table shows it now. */
  const view = (zoom: Zoom, centre: [number, number]): ZoomView | null => {
    const out = output(host.state().active);
    return out && zoomView(zoom, centre, out, table(), window.devicePixelRatio || 1);
  };
  const go = (zoom: Zoom, centre: [number, number]) => host.set({ zoom, centre: view(zoom, centre)?.centre ?? centre });
  /** To `zoom`, the frame's point under `point` staying under it. */
  const at = (zoom: (now: ZoomView) => Zoom, point: [number, number]) => {
    const s = host.state();
    const now = view(s.zoom, s.centre);
    if (!now) return;
    const to = zoom(now);
    const next = view(to, s.centre);
    if (next) go(to, centreKeeping(now, next, point, table()));
  };
  return {
    setZoom: (zoom) => go(zoom, host.state().centre),
    zoomStep(inwards) {
      const { zoom, centre } = host.state();
      const now = view(zoom, centre);
      if (now) go(stepZoom(zoom, now.fit, inwards), centre);
    },
    panBy(dx, dy) {
      const { zoom, centre } = host.state();
      const now = view(zoom, centre);
      if (zoom === 'fit' || !now) return;
      go(zoom, [now.centre[0] + dx / now.w, now.centre[1] + dy / now.h]);
    },
    setCentre: (centre) => go(host.state().zoom, centre),
    zoomToggleAt: (point) => at((now) => doubleClicked(host.state().zoom, now.fit), point),
    pinchAt: (factor, point) => at((now) => pinched(now, factor), point),
  };
}
