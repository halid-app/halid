// Edit's modes (SPEC §10.2, §7.4): the base eyedropper and Pick neutral,
// crop mode and the frame's corners. Each takes over the light table with
// a draft the keys and the mouse change: ↵ applies it, Esc cancels it, and
// the correction keys are off. The drafts are the UI's; what they may be is
// the backend's, which the samplers' dry runs and `fit_crop` ask.
import type {
  Action,
  Crop,
  CropHold,
  FrameView,
  Geometry,
  LabCorrection,
  Reply,
  Surface,
  ViewTurn,
} from '../backend/contract.gen';
import * as latency from '../backend/latency';
import { around, FAR, KEY_STEP, moved, onRebate, resized, zoomed, type Edge, type Quad } from '../domain/region';
import { edgeHold, MOVED, pushEdge, REFITTED } from '../domain/crop';
import { colourText } from '../domain/steps';
import type { DetailTab } from '../domain/types';
import type { useApp } from './app';
import { frameAt, useData } from './data';
import { blurActive } from './dom';
import type { Messages } from './messages';
import type { SliceHost } from './slice';
import { initialZoom, type ZoomState } from './zoom';

/** What a sampler's rectangle lies on, or would set: the backend's dry run of it. */
export type Probe =
  { kind: 'base'; on: Surface; base: [number, number, number] | null } | { kind: 'neutral'; steps: LabCorrection };

/** The base eyedropper on the whole capture, or Pick neutral on the photo. */
export interface SamplingMode {
  kind: 'base' | 'neutral';
  /** The rectangle, normalised in the view the sampler shows: the capture, or the frame as it renders. */
  region: Crop;
  /** The capture's view: the negative, or converted (`N`). */
  negative: boolean;
  /** The base eyedropper's zoom, 1–8×. */
  zoom: number;
  /** The latest dry run of `region`. */
  probe: Probe | null;
}

/** Crop mode (`C`): the box over the straightened frame, uncropped. */
export interface CropMode {
  kind: 'crop';
  /** The box in the frame view, as the frame would keep it. */
  draft: Crop;
  /** How the frame view was turned when the box was fitted: a turn since moves it. */
  turn: ViewTurn;
  /**
   * The box as it was set, at the mode's start or by hand since, and the
   * view's turn then: what a straighten fits again, so straightening back
   * gives it back, and what applying saves (the frame clamps it as it
   * renders). `byHand`: it was set in the mode.
   */
  chosen: { box: Crop; turn: ViewTurn };
  byHand: boolean;
  /** Back on the detected frame (`⌫`): applying resets the crop. */
  reset: boolean;
}

/** The frame's corners on the whole capture. */
export interface CornersMode {
  kind: 'corners';
  /** TL, TR, BR, BL, normalised in the capture view. */
  draft: Quad;
  /** The corner the keys move (Tab), 0–3. */
  selected: number;
  negative: boolean;
  /** Back on the detected corners (`⌫`): applying detects again. */
  detected: boolean;
}

export type EditMode = SamplingMode | CropMode | CornersMode;
export type ModeKind = EditMode['kind'];

export interface ModeState {
  /** A mode open in Edit: a sampler, crop mode or the frame's corners. */
  mode: EditMode | null;
}

export const initialMode = (): ModeState => ({ mode: null });

/** The tab each mode belongs to: another tab closes it. */
const MODE_TAB = {
  base: 'Base',
  neutral: 'Lab',
  crop: 'Frame',
  corners: 'Frame',
} as const satisfies Record<ModeKind, DetailTab>;

export interface ModeActions {
  startMode(kind: ModeKind): void;
  /** A rectangle drawn or dragged with the mouse. */
  setRegion(region: Crop): void;
  /** A crop box dragged with the mouse, holding what the hand did: fitted by the backend. */
  setCropDraft(crop: Crop, hold: CropHold): void;
  /** A corner dragged with the mouse, which it also selects. */
  setCorner(i: number, p: [number, number]): void;
  /** The arrows: the rectangle, the box or the selected corner (⇧: ten times as far). */
  modeMove(dx: number, dy: number, far: boolean): void;
  /**
   * The open frame's geometry changed, whatever changed it (a straighten,
   * a turn, new corners, an undo): the crop box is fitted to the picture
   * it now sits on.
   */
  geometryChanged(before: Geometry, after: Geometry): void;
  /** Alt+arrows: an edge out, or (with ⇧) in. */
  modeResize(edge: Edge, out: boolean): void;
  /** `⌫`: back to the detected frame or corners. */
  modeReset(): void;
  /** Tab: the next corner (or the previous). */
  modeNextCorner(by: 1 | -1): void;
  /** `N`: the capture as the negative or converted. */
  toggleNegative(): void;
  zoomMode(inwards: boolean): void;
  /** `,` `.` in crop mode: straighten, which applies at once. */
  straightenInMode(clockwise: boolean, coarse: boolean): Promise<void>;
  applyMode(): Promise<void>;
  cancelMode(): void;
}

/** What the modes need from the app store they live in: a mode opens on Edit, on its tab, its view fitted. */
export interface ModeHost extends SliceHost<
  ModeState,
  Partial<ModeState & ZoomState> & { screen?: 'detail'; detailTab?: DetailTab }
> {
  /** The active frame's ID. */
  frame(): string | undefined;
  act(action: Action): Promise<Reply | null>;
}

const view = (id: string | undefined): FrameView | undefined => (id ? useData.getState().frames[id] : undefined);

/** A mode's reactions to the stores. */
export function watchMode(app: typeof useApp) {
  // The crop box sits on its frame's geometry: when that changes under it,
  // whatever changed it (a straighten, a turn, new corners, an undo), the box
  // is fitted to the picture again.
  useData.subscribe((d, prev) => {
    const id = frameAt(d, app.getState().active);
    const [before, after] = id ? [prev.frames[id]?.edit.geometry, d.frames[id]?.edit.geometry] : [];
    if (before && after && before !== after) app.getState().geometryChanged(before, after);
  });
  // A mode belongs to its frame and its tab: moving to another frame, tab or
  // page closes it, as Esc does.
  app.subscribe((s, prev) => {
    if (!s.mode) return;
    if (s.screen !== 'detail' || s.active !== prev.active || s.detailTab !== MODE_TAB[s.mode.kind])
      app.setState({ mode: null });
  });
}

/** A dry run that can't answer yet (the frame hasn't rendered) says nothing. */
const QUIET: Messages = { noCapture: null, notRendered: null, inactive: null };

const sameQuad = (a: Quad, b: readonly (readonly number[])[]) =>
  a.every((p, i) => Math.abs(p[0] - b[i][0]) < 1e-6 && Math.abs(p[1] - b[i][1]) < 1e-6);

/** What a crop box sits on: a frame's geometry but its crop. */
const underCrop = (g: Geometry) => JSON.stringify({ ...g, crop: null });

const sameCrop = (a: Crop, b: Crop) =>
  Math.abs(a.x - b.x) < 1e-6 && Math.abs(a.y - b.y) < 1e-6 && Math.abs(a.w - b.w) < 1e-6 && Math.abs(a.h - b.h) < 1e-6;

export function modeActions(host: ModeHost): ModeActions {
  const mode = () => host.state().mode;
  const setMode = (m: EditMode | null, also?: { screen: 'detail'; detailTab: DetailTab }) =>
    // A mode opens on the whole frame: the view fits.
    host.set({ mode: m, ...(m && !mode() ? initialZoom() : {}), ...also });

  /** A sampler's command on its rectangle: a dry run, or applied. */
  const sample = (m: SamplingMode, frame: string, apply: boolean, messages?: Messages) =>
    host.send({ type: m.kind === 'base' ? 'sampleBase' : 'pickNeutral', frame, region: m.region, apply }, messages);

  /**
   * Ask what the rectangle lies on, or would set. One dry run at a time:
   * while one is out, the rectangle may move on, and the latest is asked
   * about when it returns.
   */
  let probing = false;
  const probe = async () => {
    const m = mode();
    const frame = host.frame();
    if (!m || (m.kind !== 'base' && m.kind !== 'neutral') || !frame || probing) return;
    probing = true;
    const reply = await sample(m, frame, false, QUIET);
    probing = false;
    const now = mode();
    if (now?.kind !== m.kind) return;
    if (now.region !== m.region) return void probe();
    if (reply?.type === 'baseProbed') setMode({ ...now, probe: { kind: 'base', on: reply.on, base: reply.base } });
    else if (reply?.type === 'neutralPicked') setMode({ ...now, probe: { kind: 'neutral', steps: reply.steps } });
  };

  const withRegion = (region: Crop) => {
    const m = mode();
    if ((m?.kind !== 'base' && m?.kind !== 'neutral') || region === m.region) return;
    setMode({ ...m, region });
    void probe();
  };

  /**
   * The crop box as the frame would keep it (`fit_crop`). It only ever
   * shows fitted: drawn where the hand alone put it, past the picture's
   * edge, it would jump back and forth as the fits came in. One fit is out
   * at a time; every reply shows, and the latest box asked for meanwhile
   * goes next.
   */
  let fitting: Promise<void> | null = null;
  let wanted: { crop: Crop | null; hold: CropHold; drawnIn: ViewTurn; byHand: boolean } | undefined;
  /**
   * Fit a box: one set by hand becomes the chosen one; a refit of the
   * chosen one only changes what shows, unless the view turned, when the
   * chosen box turns with it.
   */
  const fit = (crop: Crop | null, hold: CropHold, byHand: boolean) => {
    const m = mode();
    if (m?.kind !== 'crop') return fitting;
    const drawnIn = byHand || crop === null ? m.turn : m.chosen.turn;
    wanted = { crop, hold, drawnIn, byHand };
    fitting ??= (async () => {
      while (wanted) {
        const { crop, hold, drawnIn, byHand } = wanted;
        wanted = undefined;
        const frame = host.frame();
        const reply = frame
          ? await host.send({ type: 'fitCrop', frame, ...(crop ? { crop } : {}), hold, drawnIn }, QUIET)
          : null;
        const now = mode();
        if (now?.kind !== 'crop' || reply?.type !== 'crop') continue;
        const turned = reply.turn.rotate90 !== drawnIn.rotate90 || reply.turn.flip !== drawnIn.flip;
        const chosen = byHand || crop === null || turned;
        setMode({
          ...now,
          draft: reply.crop,
          turn: reply.turn,
          reset: crop === null,
          ...(chosen ? { chosen: { box: reply.crop, turn: reply.turn }, byHand: now.byHand || byHand } : {}),
        });
      }
      fitting = null;
    })();
    return fitting;
  };
  const withCrop = (draft: Crop, hold: CropHold) => {
    if (mode()?.kind === 'crop') void fit(draft, hold, true);
  };

  const withCorner = (i: number, p: [number, number]) => {
    const m = mode();
    if (m?.kind !== 'corners') return;
    const draft = m.draft.map((q, j) =>
      j === i ? [Math.max(0, Math.min(1, p[0])), Math.max(0, Math.min(1, p[1]))] : q,
    ) as Quad;
    setMode({ ...m, draft, selected: i, detected: false });
  };

  return {
    startMode(kind) {
      const id = host.frame();
      const frame = view(id);
      if (!frame) return;
      const layout = frame.layout;
      blurActive();
      const also = { screen: 'detail' as const, detailTab: MODE_TAB[kind] };
      if (kind === 'crop' || kind === 'corners') {
        // The frame view and the capture view need the frame's layout: a render's.
        if (!layout) return host.toast('Wait for the frame to render');
        if (kind === 'crop') {
          const { turn } = layout;
          return setMode(
            { kind, draft: layout.crop, turn, reset: false, chosen: { box: layout.crop, turn }, byHand: false },
            also,
          );
        }
        return setMode({ kind, draft: layout.corners, selected: 0, negative: true, detected: false }, also);
      }
      // The base eyedropper starts on the rebate above the frame; Pick neutral mid-frame.
      const region = kind === 'base' ? onRebate(layout?.corners ?? null) : around([0.5, 0.5], 0.1, 0.12);
      setMode({ kind, region, negative: true, zoom: 1, probe: null }, also);
      void probe();
    },
    setRegion: withRegion,
    setCropDraft: withCrop,
    setCorner: withCorner,
    modeMove(dx, dy, far) {
      const m = mode();
      const by = KEY_STEP * (far ? FAR : 1);
      if (m?.kind === 'base' || m?.kind === 'neutral') withRegion(moved(m.region, dx * by, dy * by));
      else if (m?.kind === 'crop') withCrop({ ...m.draft, x: m.draft.x + dx * by, y: m.draft.y + dy * by }, MOVED);
      else if (m?.kind === 'corners') {
        // A tenth of a key's step for a corner, the same in pixels across and down.
        const size = view(host.frame())?.layout?.captureSize ?? [3, 2];
        const step = by / 5;
        const q = m.draft[m.selected];
        withCorner(m.selected, [q[0] + dx * step, q[1] + dy * step * (size[0] / size[1])]);
      }
    },
    modeResize(edge, out) {
      const m = mode();
      const by = out ? KEY_STEP : -KEY_STEP;
      if (m?.kind === 'base' || m?.kind === 'neutral') withRegion(resized(m.region, edge, by));
      else if (m?.kind === 'crop') {
        const size = view(host.frame())?.layout?.frameSize;
        if (size) withCrop(pushEdge(m.draft, edge, by, size), edgeHold(m.draft, edge));
      }
    },
    geometryChanged(before, after) {
      const m = mode();
      // From the box as it was set, not as it was last fitted: straightening back gives it back.
      if (m?.kind === 'crop' && underCrop(before) !== underCrop(after))
        void fit(m.reset ? null : m.chosen.box, REFITTED, false);
    },
    modeReset() {
      const m = mode();
      if (m?.kind === 'crop') void fit(null, REFITTED, true);
      else if (m?.kind === 'corners') {
        const detected = view(host.frame())?.layout?.detected;
        if (detected) setMode({ ...m, draft: detected, detected: true });
        else host.toast('Detection found no frame here: place the corners by hand');
      }
    },
    modeNextCorner(by) {
      const m = mode();
      if (m?.kind === 'corners') setMode({ ...m, selected: (m.selected + by + 4) % 4 });
    },
    toggleNegative() {
      const m = mode();
      if (m?.kind === 'base' || m?.kind === 'corners') setMode({ ...m, negative: !m.negative });
    },
    zoomMode(inwards) {
      const m = mode();
      if (m?.kind === 'base') setMode({ ...m, zoom: zoomed(m.zoom, inwards) });
    },
    async straightenInMode(clockwise, coarse) {
      if (mode()?.kind !== 'crop') return;
      await host.act({
        type: 'control',
        control: 'straighten',
        op: { type: 'nudge', direction: clockwise ? 'increase' : 'decrease', coarse },
      });
    },
    async applyMode() {
      const m = mode();
      const id = host.frame();
      const frame = view(id);
      if (!m || !id || !frame) return;
      latency.changed(id);
      switch (m.kind) {
        case 'base':
        case 'neutral': {
          if (!(await sample(m, id, true))) return;
          setMode(null);
          const p = m.probe;
          if (m.kind === 'base') host.toast(`Film base from frame ${frame.index}’s rebate, for every frame`);
          else host.toast(p?.kind === 'neutral' ? `Neutral picked: ${colourText(p.steps)}` : 'Neutral picked');
          return;
        }
        case 'crop': {
          // The box as last fitted: a fit still out lands first.
          await fitting;
          const now = mode();
          if (now?.kind !== 'crop') return;
          // The box as set: the frame clamps it as it renders, so it grows back when straightened back.
          const kept = frame.layout?.crop;
          const ok = now.reset
            ? await host.act({ type: 'resetCrop' })
            : !now.byHand || (kept && sameCrop(now.chosen.box, kept))
              ? true
              : await host.act({ type: 'setCrop', crop: now.chosen.box });
          if (ok) setMode(null);
          return;
        }
        case 'corners': {
          const detected = frame.layout?.detected;
          const again = m.detected && detected && sameQuad(m.draft, detected);
          const ok = again
            ? await host.send({ type: 'detectAgain', frames: [id] })
            : await host.act({ type: 'placeCorners', corners: m.draft });
          if (!ok) return;
          setMode(null);
          host.toast(
            again ? `Frame ${frame.index} back on its detected corners` : `Corners placed on frame ${frame.index}`,
          );
          return;
        }
      }
    },
    cancelMode() {
      if (mode()) setMode(null);
    },
  };
}
