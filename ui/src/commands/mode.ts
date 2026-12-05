// Edit's modes (SPEC §10.2, §7.4): ↵ applies and Esc cancels, never accepting the frame.
import { sideOf } from '../domain/corners';
import { ARROWS, type Edge } from '../domain/region';
import { useApp } from '../store/app';
import { useData } from '../store/data';
import type { ModeKind } from '../store/mode';
import { defineCommands } from './define';

const s = () => useApp.getState();

const kind =
  (...kinds: ModeKind[]) =>
  () => {
    const m = s().mode;
    return !!m && kinds.includes(m.kind);
  };
/** A side of the frame is selected in corners mode: what steps to an edge. */
const onSide = () => {
  const m = s().mode;
  return m?.kind === 'corners' && sideOf(m.selected) !== null;
};

/** Each edge pushed out (Alt+arrows) or pulled in (Alt+⇧+arrows), for hints and the shortcut sheet. */
export const resizes = (out: boolean) =>
  ARROWS.map(({ edge }) => ({ command: 'mode.resize' as const, args: { edge, out } }));

/** Off on B&W, which has no colour steps (FR-LAB-13, -18). */
export const hasColour = () => useData.getState().open?.variant.meta.filmType !== 'bw';

export const modeCommands = defineCommands({
  'edit.pickNeutral': {
    title: 'Pick neutral…',
    enabled: hasColour,
    run: () => s().startMode('neutral'),
  },
  'edit.sampleBase': { title: 'Sample the film base…', run: () => s().startMode('base') },
  'edit.crop': { title: 'Crop mode', run: () => s().startMode('crop') },
  'edit.corners': { title: 'Edit the frame’s corners…', run: () => s().startMode('corners') },
  'edit.detectAgain': { title: 'Detect the frame again', run: () => void s().detectAgain() },
  'edit.resetCrop': { title: 'Reset the crop to the detected frame', run: () => s().resetCrop() },

  'mode.apply': { title: 'Apply', run: () => void s().applyMode() },
  'mode.cancel': { title: 'Cancel', run: () => s().cancelMode() },
  // Only with a step to undo or redo: the palette offers it then, and its key does nothing otherwise.
  'mode.undo': { title: 'Undo in the mode', enabled: () => s().modeCanWalk(true), run: () => void s().modeUndo() },
  'mode.redo': { title: 'Redo in the mode', enabled: () => s().modeCanWalk(false), run: () => void s().modeRedo() },
  'mode.move': {
    title: 'Move the rectangle, box or corner',
    run: (a: { dx: number; dy: number; coarse?: boolean }, ctx) => s().modeMove(a.dx, a.dy, !!a.coarse, !!ctx.repeat),
  },
  'mode.resize': {
    title: 'Push an edge out or pull it in',
    enabled: kind('base', 'neutral', 'crop'),
    run: (a: { edge: Edge; out: boolean }, ctx) => s().modeResize(a.edge, a.out, !!ctx.repeat),
  },
  'mode.reset': { title: 'Back to the detected frame', enabled: kind('crop', 'corners'), run: () => s().modeReset() },
  'mode.nextCorner': { title: 'Next corner or side', enabled: kind('corners'), run: () => s().modeNextCorner(1) },
  'mode.previousCorner': {
    title: 'Previous corner or side',
    enabled: kind('corners'),
    run: () => s().modeNextCorner(-1),
  },
  // FR-GEO-09: the edges detection found, a key's step at a time.
  'mode.edgeOut': { title: 'Side to the next edge out', enabled: onSide, run: () => void s().stepToEdge(true) },
  'mode.edgeIn': { title: 'Side to the next edge in', enabled: onSide, run: () => void s().stepToEdge(false) },
  'mode.negative': { title: 'Negative ↔ converted', enabled: kind('base', 'corners'), run: () => s().toggleNegative() },
  // The base eyedropper and the corners zoom the capture; Pick neutral, the frame.
  'mode.zoomIn': {
    title: 'Zoom in',
    enabled: kind('base', 'neutral', 'corners'),
    run: () => (s().mode?.kind === 'neutral' ? s().zoomStep(true) : s().zoomMode(true)),
  },
  'mode.zoomOut': {
    title: 'Zoom out',
    enabled: kind('base', 'neutral', 'corners'),
    run: () => (s().mode?.kind === 'neutral' ? s().zoomStep(false) : s().zoomMode(false)),
  },
  'mode.straighten': {
    title: 'Straighten',
    enabled: kind('crop'),
    run: (a: { clockwise: boolean; coarse?: boolean }, ctx) =>
      void s().straightenInMode(a.clockwise, !!a.coarse, !!ctx.repeat),
  },
});
