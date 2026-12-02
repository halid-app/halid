// Edit's modes (SPEC §10.2, §7.4): the drafts and their steps are the UI's; what they may be, the backend's.
import type {
  Action,
  CornersFit,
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
import { around, FAR, KEY_STEP, moved, resized, TOP_MIDDLE, zoomed, type Edge, type Quad } from '../domain/region';
import { HANDLES, holdOf, movedSide, sideOf, type Handle } from '../domain/corners';
import { edgeHold, MOVED, pushEdge, REFITTED } from '../domain/crop';
import { continues, type Run, type RunId } from '../domain/runs';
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

export interface SamplingMode {
  kind: 'base' | 'neutral';
  /** The rectangle, normalised in the view the sampler shows: the capture, or the frame as it renders. */
  region: Crop;
  negative: boolean;
  /** 1–8×. */
  zoom: number;
  probe: Probe | null;
}

/** The box over the straightened frame, uncropped. */
export interface CropMode {
  kind: 'crop';
  /** The box in the frame view, as the frame would keep it. */
  draft: Crop;
  /** How the frame view was turned when the box was fitted: a turn since moves it. */
  turn: ViewTurn;
  /** The box as last set, and the view's turn then: what a straighten fits again and applying saves. */
  chosen: { box: Crop; turn: ViewTurn };
  byHand: boolean;
  /** Back on the detected frame (`⌫`): applying resets the crop. */
  reset: boolean;
}

export interface CornersMode {
  kind: 'corners';
  /** TL, TR, BR, BL, normalised in the capture view. */
  draft: Quad;
  /** The corner or side the keys move (Tab), round the frame. */
  selected: Handle;
  negative: boolean;
  /** Back on the detected corners (`⌫`): applying detects again. */
  detected: boolean;
  /** The capture's zoom about the selected handle, 1–8×. */
  zoom: number;
}

export type EditMode = SamplingMode | CropMode | CornersMode;
export type ModeKind = EditMode['kind'];

/** A frame step is a run the mode made to the frame, undone by its number: never a change made since outside the mode. */
type ModeStep = { type: 'draft'; mode: EditMode } | { type: 'frame'; run: number };

export interface ModeState {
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

/** A drag (lib/drag.ts) or a key's auto-repeat (`held`) is a run: one step to undo (domain/runs.ts). */
export interface ModeActions {
  startMode(kind: ModeKind): void;
  setRegion(region: Crop, drag?: symbol): void;
  /** Fitted by the backend, holding what the hand did. */
  setCropDraft(crop: Crop, hold: CropHold, drag?: symbol): void;
  /** It also selects the corner; a press only selects. */
  setCorner(i: number, p: [number, number], drag?: symbol): void;
  /** `draft`: the corners as side `k`, dragged square to itself, leaves them; it also selects the side, a press only selects. */
  setSide(k: number, draft: Quad, drag?: symbol): void;
  /** Fitted to the edges within `tolerance` (a share of the capture's width), or left where it is (`null`, Alt held): one step with its drag. */
  dropHandle(run: symbol, tolerance: number | null): Promise<void>;
  /** The selected side onto the next edge found beyond it, outwards or inwards (FR-GEO-09). */
  stepToEdge(outward: boolean): Promise<void>;
  /** The arrows: the rectangle, the box, or the selected corner or side (⇧: ten times as far). */
  modeMove(dx: number, dy: number, far: boolean, held?: boolean): void;
  /** Whatever changed the open frame's geometry, the crop box is fitted to the picture it now sits on. */
  geometryChanged(before: Geometry, after: Geometry): void;
  /** Alt+arrows: an edge out, or (with ⇧) in. */
  modeResize(edge: Edge, out: boolean, held?: boolean): void;
  /** `⌫`: back to the detected frame or corners. */
  modeReset(): void;
  modeNextCorner(by: 1 | -1): void;
  toggleNegative(): void;
  zoomMode(inwards: boolean): void;
  /** `,` `.` in crop mode: straighten, which applies at once. */
  straightenInMode(clockwise: boolean, coarse: boolean, held?: boolean): Promise<void>;
  /** Ctrl+Z: the mode's newest step undone, back to where it opened; never the frame's earlier changes. */
  modeUndo(): Promise<void>;
  modeRedo(): Promise<void>;
  /** Whether there's a step to undo (`back`) or redo, or a fit still out may keep one to undo. */
  modeCanWalk(back: boolean): boolean;
  applyMode(): Promise<void>;
  cancelMode(): void;
}

/** A mode opens on Edit, on its tab, its view fitted. */
export interface ModeHost extends SliceHost<
  ModeState,
  Partial<ModeState & ZoomState> & { screen?: 'detail'; detailTab?: DetailTab }
> {
  frame(): string | undefined;
  act(action: Action): Promise<Reply | null>;
  newRun(): number;
}

const view = (id: string | undefined): FrameView | undefined => (id ? useData.getState().frames[id] : undefined);

export function watchMode(app: typeof useApp) {
  useData.subscribe((d, prev) => {
    const id = frameAt(d, app.getState().active);
    const [before, after] = id ? [prev.frames[id]?.edit.geometry, d.frames[id]?.edit.geometry] : [];
    if (before && after && before !== after) app.getState().geometryChanged(before, after);
  });
  // Another frame, tab or page closes the mode, as Esc does.
  app.subscribe((s, prev) => {
    if (!s.mode) return;
    if (s.screen !== 'detail' || s.active !== prev.active || s.detailTab !== MODE_TAB[s.mode.kind])
      app.setState({ mode: null });
  });
}

/** A dry run that can't answer yet (the frame hasn't rendered) says nothing. */
const QUIET: Messages = { noCapture: null, notRendered: null, inactive: null };

const samePoint = (a: readonly number[], b: readonly number[]) =>
  Math.abs(a[0] - b[0]) < 1e-6 && Math.abs(a[1] - b[1]) < 1e-6;

const sameQuad = (a: Quad, b: readonly (readonly number[])[]) => a.every((p, i) => samePoint(p, b[i]));

/** What a crop box sits on: a frame's geometry but its crop. */
const underCrop = (g: Geometry) => JSON.stringify({ ...g, crop: null });

const sameCrop = (a: Crop, b: Crop) =>
  Math.abs(a.x - b.x) < 1e-6 && Math.abs(a.y - b.y) < 1e-6 && Math.abs(a.w - b.w) < 1e-6 && Math.abs(a.h - b.h) < 1e-6;

const clamp01 = (v: number) => Math.max(0, Math.min(1, v));

export function modeActions(host: ModeHost): ModeActions {
  const mode = () => host.state().mode;
  const setMode = (m: EditMode | null, also?: { screen: 'detail'; detailTab: DetailTab }) =>
    // A mode opens on the whole frame: the view fits.
    host.set({ mode: m, ...(m && !mode() ? initialZoom() : {}), ...also });

  /** The open mode's steps, newest last: to undo, and undone to redo. */
  const past: ModeStep[] = [];
  const future: ModeStep[] = [];
  /** The last change by hand, while its run can go on. */
  let last: Run | null = null;
  /** The number of crop mode's run of straightening, for the backend. */
  let straightening = 0;

  /** Whether a change by hand in run `id` begins a step: it doesn't go on with the last one's run. */
  const begins = (id: RunId, held: boolean) => {
    const now = Date.now();
    const fresh = !continues(last, id, held, now);
    last = { id, at: now };
    return fresh;
  };
  /** A step to undo, the newest: what was undone can't be redone after it. */
  const keep = (step: ModeStep) => {
    past.push(step);
    future.length = 0;
  };
  /** The first change of a run keeps the mode as it was, to undo. */
  const change = (next: EditMode, id: RunId, held: boolean) => {
    const m = mode();
    if (!m) return;
    if (begins(id, held)) keep({ type: 'draft', mode: m });
    setMode(next);
  };

  const sample = (m: SamplingMode, frame: string, apply: boolean, messages?: Messages) =>
    host.send({ type: m.kind === 'base' ? 'sampleBase' : 'pickNeutral', frame, region: m.region, apply }, messages);

  /** One dry run at a time: the rectangle moves on meanwhile, and the latest is asked about when it returns. */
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

  const withRegion = (region: Crop, id: RunId, held: boolean) => {
    const m = mode();
    if ((m?.kind !== 'base' && m?.kind !== 'neutral') || sameCrop(region, m.region)) return;
    change({ ...m, region }, id, held);
    void probe();
  };

  /** One fit out at a time, and the box only shows fitted: past the picture's edge it would jump as the fits came in. */
  let fitting: Promise<void> | null = null;
  let wanted: { crop: Crop | null; hold: CropHold; drawnIn: ViewTurn; byHand: boolean; run: RunId | null } | undefined;
  /** A run by hand none of whose fits has changed the box yet: a move that can't move keeps no step. */
  let begun: RunId | null = null;
  /** A box set by hand becomes the chosen one; a refit only changes what shows, unless the view turned. */
  const fit = (crop: Crop | null, hold: CropHold, byHand: boolean, id: RunId | null = null, held = false) => {
    const m = mode();
    if (m?.kind !== 'crop') return fitting;
    const drawnIn = byHand || crop === null ? m.turn : m.chosen.turn;
    if (id !== null && begins(id, held)) begun = id;
    wanted = { crop, hold, drawnIn, byHand, run: id };
    fitting ??= (async () => {
      while (wanted) {
        const { crop, hold, drawnIn, byHand, run } = wanted;
        wanted = undefined;
        const frame = host.frame();
        const reply = frame
          ? await host.send({ type: 'fitCrop', frame, ...(crop ? { crop } : {}), hold, drawnIn }, QUIET)
          : null;
        const now = mode();
        if (now?.kind !== 'crop' || reply?.type !== 'crop') continue;
        const turned = reply.turn.rotate90 !== drawnIn.rotate90 || reply.turn.flip !== drawnIn.flip;
        const chosen = byHand || crop === null || turned;
        if (run !== null && run === begun && (!sameCrop(reply.crop, now.draft) || (crop === null) !== now.reset)) {
          keep({ type: 'draft', mode: now });
          begun = null;
        }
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
  const withCrop = (draft: Crop, hold: CropHold, id: RunId, held: boolean) => {
    if (mode()?.kind === 'crop') void fit(draft, hold, true, id, held);
  };
  const refit = (m: CropMode) => fit(m.reset ? null : m.chosen.box, REFITTED, false);

  /** Where the draft is already, the handle is only selected. */
  const withDraft = (next: Quad, selected: Handle, id: RunId, held: boolean) => {
    const m = mode();
    if (m?.kind !== 'corners') return;
    const draft = next.map(([x, y]) => [clamp01(x), clamp01(y)]) as Quad;
    if (sameQuad(draft, m.draft)) return setMode({ ...m, selected });
    change({ ...m, draft, selected, detected: false }, id, held);
  };
  const withCorner = (i: number, p: [number, number], id: RunId, held: boolean) => {
    const m = mode();
    if (m?.kind === 'corners') withDraft(m.draft.map((q, j) => (j === i ? p : q)) as Quad, 2 * i, id, held);
  };
  /** The capture's size in full-resolution pixels: what a key's step is a pixel of. */
  const captureSize = () => view(host.frame())?.layout?.captureSize;

  /** Shown in the drag's run, so a drop and its fit are one step; a draft moved meanwhile keeps the hand's place. */
  const fitCorners = async (how: CornersFit, id: RunId) => {
    const m = mode();
    const frame = host.frame();
    if (m?.kind !== 'corners' || !frame) return;
    const reply = await host.send(
      { type: 'fitCorners', frame, corners: m.draft, hold: holdOf(m.selected), how },
      QUIET,
    );
    const now = mode();
    if (now?.kind !== 'corners' || now.draft !== m.draft || reply?.type !== 'corners') return;
    withDraft(reply.corners, now.selected, id, true);
  };

  /** `N` and the zoom aren't steps: they stay as they show now. */
  const putBack = (was: EditMode, now: EditMode) => {
    const shown: { negative?: boolean; zoom?: number } = {};
    if ('negative' in now) shown.negative = now.negative;
    if ('zoom' in now) shown.zoom = now.zoom;
    setMode({ ...was, ...shown } as EditMode);
    if (was.kind === 'crop') void refit(was);
    else if (was.kind !== 'corners') void probe();
  };

  const walk = async (back: boolean) => {
    const frame = host.frame();
    if (!mode() || !frame) return;
    // A fit still out lands first, and keeps the step it begins.
    await fitting;
    const [from, to] = back ? [past, future] : [future, past];
    const step = from.pop();
    const now = mode();
    if (!step || !now) return;
    last = null;
    begun = null;
    if (step.type === 'frame') {
      const reply = await host.send({ type: back ? 'undo' : 'redo', frame, only: { run: step.run } });
      if (!reply) return;
      // A change made to the frame outside the mode since is the last: the mode's step goes.
      if (reply.type !== 'stepped')
        return host.toast(
          `The frame has changed outside the mode since: that step can’t be ${back ? 'undone' : 'redone'} here`,
        );
      to.push(step);
    } else {
      to.push({ type: 'draft', mode: now });
      putBack(step.mode, now);
    }
    host.toast(back ? 'Undo' : 'Redo');
  };

  return {
    startMode(kind) {
      const id = host.frame();
      const frame = view(id);
      if (!frame) return;
      const layout = frame.layout;
      blurActive();
      past.length = 0;
      future.length = 0;
      last = null;
      begun = null;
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
        return setMode({ kind, draft: layout.corners, selected: 0, negative: true, detected: false, zoom: 1 }, also);
      }
      // The base eyedropper starts on the rebate above the frame; Pick neutral mid-frame.
      const region = kind === 'base' ? (layout?.baseProbe ?? TOP_MIDDLE) : around([0.5, 0.5], 0.1, 0.12);
      setMode({ kind, region, negative: true, zoom: 1, probe: null }, also);
      void probe();
    },
    // A drag is its own run, held throughout; a change without one is a step of its own.
    setRegion: (region, drag) => withRegion(region, drag ?? Symbol(), true),
    setCropDraft: (crop, hold, drag) => withCrop(crop, hold, drag ?? Symbol(), true),
    setCorner: (i, p, drag) => withCorner(i, p, drag ?? Symbol(), true),
    setSide: (k, draft, drag) => withDraft(draft, 2 * k + 1, drag ?? Symbol(), true),
    async dropHandle(run, tolerance) {
      // A press that moved nothing has no run, and nothing to fit; Alt keeps where the hand let go.
      if (mode()?.kind !== 'corners' || last?.id !== run || tolerance === null) return;
      await fitCorners({ type: 'snap', tolerance }, run);
    },
    async stepToEdge(outward) {
      const m = mode();
      if (m?.kind !== 'corners' || sideOf(m.selected) === null) return;
      await fitCorners({ type: 'next', outward }, Symbol('edge'));
    },
    modeMove(dx, dy, far, held = false) {
      const m = mode();
      const by = KEY_STEP * (far ? FAR : 1);
      if (m?.kind === 'base' || m?.kind === 'neutral') withRegion(moved(m.region, dx * by, dy * by), 'move', held);
      else if (m?.kind === 'crop')
        withCrop({ ...m.draft, x: m.draft.x + dx * by, y: m.draft.y + dy * by }, MOVED, 'move', held);
      else if (m?.kind === 'corners') {
        // A full-resolution pixel a press (⇧: ten); a side only square to itself, never snapped.
        const size = captureSize();
        if (!size) return;
        const px = far ? FAR : 1;
        const k = sideOf(m.selected);
        const id = `move ${m.selected}`;
        if (k === null) {
          const q = m.draft[m.selected / 2];
          withCorner(m.selected / 2, [q[0] + (dx * px) / size[0], q[1] + (dy * px) / size[1]], id, held);
        } else {
          const along = k % 2 === 0 ? dy : dx;
          if (along) withDraft(movedSide(m.draft, k, along * px, size), m.selected, id, held);
        }
      }
    },
    modeResize(edge, out, held = false) {
      const m = mode();
      const by = out ? KEY_STEP : -KEY_STEP;
      // Out and in alike, as a Lab step's up and down are one run.
      const id = `resize ${edge}`;
      if (m?.kind === 'base' || m?.kind === 'neutral') withRegion(resized(m.region, edge, by), id, held);
      else if (m?.kind === 'crop') {
        const size = view(host.frame())?.layout?.frameSize;
        if (size) withCrop(pushEdge(m.draft, edge, by, size), edgeHold(m.draft, edge), id, held);
      }
    },
    geometryChanged(before, after) {
      const m = mode();
      // From the box as it was set, not as it was last fitted: straightening back gives it back.
      if (m?.kind === 'crop' && underCrop(before) !== underCrop(after)) void refit(m);
    },
    modeReset() {
      const m = mode();
      if (m?.kind === 'crop') void fit(null, REFITTED, true, 'reset');
      else if (m?.kind === 'corners') {
        const detected = view(host.frame())?.layout?.detected;
        if (!detected) host.toast('Detection found no frame here: place the corners by hand');
        // Already on them, nothing shows: no step, but ↵ detects again.
        else if (sameQuad(m.draft, detected)) setMode({ ...m, detected: true });
        else change({ ...m, draft: detected, detected: true }, 'reset', false);
      }
    },
    modeNextCorner(by) {
      const m = mode();
      if (m?.kind === 'corners') setMode({ ...m, selected: (m.selected + by + HANDLES) % HANDLES });
    },
    toggleNegative() {
      const m = mode();
      if (m?.kind === 'base' || m?.kind === 'corners') setMode({ ...m, negative: !m.negative });
    },
    zoomMode(inwards) {
      const m = mode();
      if (m?.kind === 'base' || m?.kind === 'corners') setMode({ ...m, zoom: zoomed(m.zoom, inwards) });
    },
    async straightenInMode(clockwise, coarse, held = false) {
      if (mode()?.kind !== 'crop') return;
      // A run of it is one change to the frame, and one step to undo here, as a Lab step's run is.
      const step: ModeStep | null = begins('straighten', held) ? { type: 'frame', run: host.newRun() } : null;
      if (step) {
        keep(step);
        straightening = step.run;
      }
      const reply = await host.act({
        type: 'control',
        control: 'straighten',
        op: { type: 'nudge', direction: clockwise ? 'increase' : 'decrease', coarse },
        run: straightening,
      });
      // A run whose first press changed nothing keeps no step: the next press begins its own.
      if (step && !(reply?.type === 'changed' && reply.frames > 0)) {
        past.splice(past.indexOf(step), 1);
        last = null;
      }
    },
    modeUndo: () => walk(true),
    modeRedo: () => walk(false),
    modeCanWalk: (back) => !!mode() && (back ? past.length > 0 || fitting !== null : future.length > 0),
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
