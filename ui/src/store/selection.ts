// Several frames selected in Review (FR-ROLL-03), a slice of the app store:
// where the selection began. The active frame is its other end, so moving
// it with Shift extends the selection; a move without Shift, or Esc, leaves
// one frame selected again. A paste, Sync selection, export's "these frames"
// and the Frame tab's crop and rotation go to every frame of it.
import type { FrameId } from '../backend/contract.gen';
import { clampIndex } from '../lib/lists';
import { useData } from './data';
import type { SliceHost } from './slice';

export interface SelectionState {
  /** Several frames selected: where the selection began. */
  selection: { anchor: number } | null;
}

export const initialSelection = (): SelectionState => ({ selection: null });

/** The selection's first and last frame, by position: the active frame alone without one. */
export function selectedRange(s: SelectionState & { active: number }): [number, number] {
  const a = s.selection?.anchor ?? s.active;
  return [Math.min(a, s.active), Math.max(a, s.active)];
}

/** How many frames are selected: 1 without a selection. */
export function selectedCount(s: SelectionState & { active: number }): number {
  const [lo, hi] = selectedRange(s);
  return hi - lo + 1;
}

/** The selected frames of the open scan, in order. */
export function selectedFrames(s: SelectionState & { active: number }): FrameId[] {
  const [lo, hi] = selectedRange(s);
  return useData.getState().open?.frameIds.slice(lo, hi + 1) ?? [];
}

export interface SelectionActions {
  /** Select from where the selection began (the active frame) to frame `to`, which becomes active. */
  selectTo(to: number): void;
  /** Extend by frames, or by strips. */
  selectBy(frames: number): void;
  selectStrips(strips: number): void;
  clearSelection(): void;
  /** The active frame's settings, as a paste takes them, to the rest of the selection. */
  syncSelection(): Promise<void>;
  /** The active frame's crop and rotation to the selection, or to every frame (FR-GEO-08). */
  applyGeometry(to: 'selection' | 'roll'): Promise<void>;
}

export interface SelectionHost extends SliceHost<SelectionState & { active: number }, Partial<SelectionState>> {
  /** Make frame `i` the active one, as a move does, the selection kept. */
  cursor(i: number): void;
}

export function selectionActions(host: SelectionHost): SelectionActions {
  const ids = () => useData.getState().open?.frameIds ?? [];
  const selectTo = (to: number) => {
    const n = ids().length;
    if (!n) return;
    const { active, selection } = host.state();
    const anchor = selection?.anchor ?? active;
    const next = clampIndex(to, n);
    host.set({ selection: next === anchor ? null : { anchor } });
    host.cursor(next);
  };
  return {
    selectTo,
    selectBy(frames) {
      selectTo(host.state().active + frames);
    },
    selectStrips(strips) {
      selectTo(host.state().active + strips * (useData.getState().open?.framesPerStrip ?? 6));
    },
    clearSelection() {
      host.set({ selection: null });
    },
    async syncSelection() {
      const s = host.state();
      const from = ids()[s.active];
      const others = selectedFrames(s).filter((id) => id !== from);
      if (!from || !others.length) return;
      const reply = await host.send({ type: 'sync', from, frames: others });
      if (reply?.type === 'changed') host.toast(`Frame ${s.active + 1}’s settings synced to ${others.length} frames`);
    },
    async applyGeometry(to) {
      const s = host.state();
      const from = ids()[s.active];
      const frames = (to === 'roll' ? ids() : selectedFrames(s)).filter((id) => id !== from);
      if (!from || !frames.length) return;
      const reply = await host.send({ type: 'applyGeometry', from, frames });
      if (reply?.type === 'changed')
        host.toast(
          `Frame ${s.active + 1}’s crop and rotation on ${to === 'roll' ? 'every frame' : `${frames.length} more frames`}`,
        );
    },
  };
}
