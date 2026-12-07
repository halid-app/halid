// Edit's zoom and pan (FR-VIEW-03): the centre is normalised to the frame's output, so it holds when the window changes.
import type { Size } from '../domain/shape';
import { filmstripHeight } from '../domain/filmstrip';
import { fmt } from '../domain/formats';
import { centreKeeping, doubleClicked, pinched, stepZoom, zoomView, type Zoom, type ZoomView } from '../domain/zoom';
import tokens from '../styles/design-tokens.json';
import { clampIndex } from '../lib/lists';
import { preferences, useData, type DataState } from './data';
import type { SliceHost } from './slice';

const { header, hintLine, modeBar, frameLine } = tokens.size;

interface TableState {
  sidebar: { width: number; hidden: boolean };
  mode: unknown;
  /** The filmstrip's height under it: none while it's hidden. */
  filmstrip: number;
}

/** What sits under the light table: a mode's bar, or with the sidebar hidden, the frame's line (§10.2). */
export const underTable = (s: Pick<TableState, 'sidebar' | 'mode'>): 'mode' | 'frame' | null =>
  s.mode ? 'mode' : s.sidebar.hidden ? 'frame' : null;

const UNDER = { mode: modeBar, frame: frameLine } as const;

/** The light table's size: the window less the header, hint line, sidebar and what's under it. */
export function tableSize(s: TableState, win: Size = { w: window.innerWidth, h: window.innerHeight }): Size {
  const under = underTable(s);
  return {
    w: Math.max(100, win.w - (s.sidebar.hidden ? 0 : s.sidebar.width)),
    h: Math.max(100, win.h - header - hintLine - (under ? UNDER[under] : 0) - s.filmstrip),
  };
}

/** The filmstrip's height in a window `winH` high, as Edit shows the open scan (FR-LAB-01); none while it's hidden or there's no room. */
export function filmstripRoom(d: Pick<DataState, 'preferences' | 'open' | 'rolls'>, winH: number): number {
  const roll = d.open && d.rolls[d.open.roll];
  return roll && preferences(d).editFilmstrip ? filmstripHeight(winH, fmt(roll.format).sp) : 0;
}

export interface ZoomState {
  zoom: Zoom;
  /** The view's centre on the frame, normalised to its output. */
  centre: [number, number];
}

export const initialZoom = (): ZoomState => ({ zoom: 'fit', centre: [0.5, 0.5] });

export interface ZoomActions {
  setZoom(zoom: Zoom): void;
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

export type ZoomHost = SliceHost<ZoomState & Omit<TableState, 'filmstrip'> & { active: number }, Partial<ZoomState>>;

/** The active frame's output size in pixels, once a render has said. */
function output(active: number): Size | null {
  const d = useData.getState();
  const id = d.open?.frameIds[clampIndex(active, d.open.frameIds.length)];
  const size = id ? d.frames[id]?.layout?.outputSize : undefined;
  return size ? { w: size[0], h: size[1] } : null;
}

export function zoomActions(host: ZoomHost): ZoomActions {
  const table = () => tableSize({ ...host.state(), filmstrip: filmstripRoom(useData.getState(), window.innerHeight) });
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
