// Edit's zoom and pan (FR-VIEW-03), a slice of the app store: how far in,
// and where the view's centre is on the frame, normalised to its output so
// it holds when the window changes. The light table's size comes from the
// window, as the light table lays itself out.
import { stepZoom, zoomView, type Size, type Zoom, type ZoomView } from '../domain/zoom';
import tokens from '../styles/design-tokens.json';
import { useData } from './data';

const { header, hintLine, modeBar } = tokens.size;

/** The light table's size: the window less the header, hint line, sidebar and mode bar. */
export function tableSize(sidebar: number, mode: boolean, win: Size = { w: window.innerWidth, h: window.innerHeight }): Size {
  return { w: Math.max(100, win.w - sidebar), h: Math.max(100, win.h - header - hintLine - (mode ? modeBar : 0)) };
}

export interface ZoomState {
  zoom: Zoom;
  /** The view's centre on the frame, normalised to its output. */
  centre: [number, number];
}

export interface ZoomActions {
  setZoom(zoom: Zoom): void;
  /** `Ctrl =` / `Ctrl −`: the next step in or out. */
  zoomStep(inwards: boolean): void;
  /** Alt+arrows, or a drag: move the view by CSS pixels. */
  panBy(dx: number, dy: number): void;
  /** The navigator: the view centred on this point of the frame. */
  setCentre(centre: [number, number]): void;
}

/** What the zoom needs from the app store it lives in. */
export interface ZoomHost {
  state(): ZoomState & { sidebar: { width: number; hidden: boolean }; mode: unknown; active: number };
  set(p: Partial<ZoomState>): void;
}

/** The active frame's output size in pixels, once a render has said. */
function output(active: number): Size | null {
  const d = useData.getState();
  const id = d.open?.frameIds[Math.max(0, Math.min(d.open.frameIds.length - 1, active))];
  const size = id ? d.frames[id]?.layout?.outputSize : undefined;
  return size ? { w: size[0], h: size[1] } : null;
}

export function zoomActions(host: ZoomHost): ZoomActions {
  /** The active frame at this zoom and centre, as the light table shows it now. */
  const view = (zoom: Zoom, centre: [number, number]): ZoomView | null => {
    const s = host.state();
    const out = output(s.active);
    const table = tableSize(s.sidebar.hidden ? 0 : s.sidebar.width, !!s.mode);
    return out && zoomView(zoom, centre, out, table, window.devicePixelRatio || 1);
  };
  const go = (zoom: Zoom, centre: [number, number]) =>
    host.set({ zoom, centre: view(zoom, centre)?.centre ?? centre });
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
  };
}
