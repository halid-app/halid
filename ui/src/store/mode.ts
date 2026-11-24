// Edit's modes (SPEC §10.2, §7.4): the base eyedropper and Pick neutral,
// crop mode and the frame's corners. Each takes over the light table with
// a draft the keys and the mouse change: ↵ applies it, Esc cancels it, and
// the correction keys are off. Ctrl+Z undoes the mode's own steps, newest
// first, back to where it opened. The drafts are the UI's, and so are their
// steps; what they may be is the backend's, which the samplers' dry runs,
// `fit_crop` and `fit_corners` ask.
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
  /** The corner or side the keys move (Tab), round the frame (domain/corners.ts). */
  selected: Handle;
  negative: boolean;
  /** Back on the detected corners (`⌫`): applying detects again. */
  detected: boolean;
  /** The capture's zoom about the selected handle, 1–8×. */
  zoom: number;
}

export type EditMode = SamplingMode | CropMode | CornersMode;
export type ModeKind = EditMode['kind'];

/**
 * One step to undo in a mode: the mode as it was before a run of changes
 * by hand, or a run of changes the mode made to the frame (crop mode's
 * straightening), which the frame's own undo takes back by the run's number,
 * so never a change made outside the mode since.
 */
type ModeStep = { type: 'draft'; mode: EditMode } | { type: 'frame'; run: number };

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

/**
 * The mode's changes by hand. Each says its drag (lib/drag.ts), or a key's
 * auto-repeat (`held`): a run of them is one step to undo (domain/runs.ts).
 */
export interface ModeActions {
  startMode(kind: ModeKind): void;
  /** A rectangle drawn or dragged with the mouse. */
  setRegion(region: Crop, drag?: symbol): void;
  /** A crop box dragged with the mouse, holding what the hand did: fitted by the backend. */
  setCropDraft(crop: Crop, hold: CropHold, drag?: symbol): void;
  /** A corner dragged with the mouse, which it also selects; pressed, only selects. */
  setCorner(i: number, p: [number, number], drag?: symbol): void;
  /** Side `k` dragged square to itself (the corners as it leaves them), which it also selects; pressed, only selects. */
  setSide(k: number, draft: Quad, drag?: symbol): void;
  /**
   * A corner or side let go after drag `run`: fitted to the edges found
   * within `tolerance` (a share of the capture's width), or where the hand
   * let go (`null`, Alt held). The fit is the drag's own step to undo.
   */
  dropHandle(run: symbol, tolerance: number | null): Promise<void>;
  /** The selected side onto the next edge found beyond it, outwards or inwards (FR-GEO-09). */
  stepToEdge(outward: boolean): Promise<void>;
  /** The arrows: the rectangle, the box, or the selected corner or side (⇧: ten times as far). */
  modeMove(dx: number, dy: number, far: boolean, held?: boolean): void;
  /**
   * The open frame's geometry changed, whatever changed it (a straighten,
   * a turn, new corners, an undo): the crop box is fitted to the picture
   * it now sits on.
   */
  geometryChanged(before: Geometry, after: Geometry): void;
  /** Alt+arrows: an edge out, or (with ⇧) in. */
  modeResize(edge: Edge, out: boolean, held?: boolean): void;
  /** `⌫`: back to the detected frame or corners. */
  modeReset(): void;
  /** Tab: the next corner or side round the frame (or the previous). */
  modeNextCorner(by: 1 | -1): void;
  /** `N`: the capture as the negative or converted. */
  toggleNegative(): void;
  zoomMode(inwards: boolean): void;
  /** `,` `.` in crop mode: straighten, which applies at once. */
  straightenInMode(clockwise: boolean, coarse: boolean, held?: boolean): Promise<void>;
  /** Ctrl+Z: the mode's newest step undone, back to where it opened; never the frame's earlier changes. */
  modeUndo(): Promise<void>;
  /** Ctrl+⇧+Z: the step undone last, redone. */
  modeRedo(): Promise<void>;
  /** Whether there's a step to undo (`back`) or redo, or a fit still out may keep one to undo. */
  modeCanWalk(back: boolean): boolean;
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
  /** A new run's number, for the backend (`RunId`). */
  newRun(): number;
}

const view = (id: string | undefined): FrameView | undefined => (id ? useData.getState().frames[id] : undefined);

export function watchMode(app: typeof useApp) {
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
  /** The mode changed by hand to `next`: the first change of a run keeps the mode as it was, to undo. */
  const change = (next: EditMode, id: RunId, held: boolean) => {
    const m = mode();
    if (!m) return;
    if (begins(id, held)) keep({ type: 'draft', mode: m });
    setMode(next);
  };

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

  const withRegion = (region: Crop, id: RunId, held: boolean) => {
    const m = mode();
    if ((m?.kind !== 'base' && m?.kind !== 'neutral') || sameCrop(region, m.region)) return;
    change({ ...m, region }, id, held);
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
  let wanted: { crop: Crop | null; hold: CropHold; drawnIn: ViewTurn; byHand: boolean; run: RunId | null } | undefined;
  /**
   * The run by hand whose step to undo has begun, while none of its fits
   * has changed the box: the box as it was is kept with the first that
   * does, so a move that can't move keeps no step.
   */
  let begun: RunId | null = null;
  /**
   * Fit a box: one set by hand (in run `id`) becomes the chosen one; a
   * refit of the chosen one only changes what shows, unless the view
   * turned, when the chosen box turns with it.
   */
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
  /** Crop mode's box as chosen, fitted again to the picture it sits on now. */
  const refit = (m: CropMode) => fit(m.reset ? null : m.chosen.box, REFITTED, false);

  /** The corners mode's draft moved by hand, `selected` the handle that moved it; where it is already, only selected. */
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

  /**
   * The draft fitted by the backend (`fit_corners`), as the hand left it:
   * shown in the same run, so a drop and its fit are one step to undo. A
   * draft moved again meanwhile keeps the hand's place.
   */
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

  /**
   * A step's mode back, as the mode shows now (`N` and the zoom aren't
   * steps), and what follows from it: the box fitted to the picture as it
   * is, the rectangle asked about.
   */
  const putBack = (was: EditMode, now: EditMode) => {
    const shown: { negative?: boolean; zoom?: number } = {};
    if ('negative' in now) shown.negative = now.negative;
    if ('zoom' in now) shown.zoom = now.zoom;
    setMode({ ...was, ...shown } as EditMode);
    if (was.kind === 'crop') void refit(was);
    else if (was.kind !== 'corners') void probe();
  };

  /** Undo (`back`) or redo the mode's newest step. */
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
      const reply = await host.send({ type: back ? 'undo' : 'redo', frame, run: step.run });
      if (!reply) return;
      // A change made to the frame outside the mode since is the last: the mode's step goes.
      if (reply.type !== 'changed')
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
      // A run whose first press changed nothing (refused, or at the end of its range) made no
      // change to undo: it keeps no step, and the next press begins a run of its own, and a step.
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
