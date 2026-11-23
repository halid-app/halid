// Keys for Edit's modes (SPEC §10.2, §7.4): the base eyedropper, Pick
// neutral, crop mode and the frame's corners. ↵ applies and Esc cancels,
// never accepting the frame. The arrows move the rectangle, the box or the
// selected corner or side (⇧ ten times as far); Alt+arrows push an edge out
// and Alt+⇧+arrows pull it in; ⌫ goes back to the detected frame or
// corners; Tab chooses a corner or side; `=` `−` step a side to the next
// edge found; `N` shows the capture as the negative or converted; `Ctrl = −`
// zooms the capture; `,` `.` straighten. Ctrl+Z and Ctrl+⇧+Z undo and redo
// in the mode, never the library's undo they shadow.
import { sideOf } from '../domain/corners';
import { ARROWS, type Edge } from '../domain/region';
import { useApp } from '../store/app';
import type { ModeKind } from '../store/mode';
import { defineCommands } from './define';

const s = () => useApp.getState();

const open = () => !!s().mode;
const kind =
  (...kinds: ModeKind[]) =>
  () => {
    const m = s().mode;
    return !!m && kinds.includes(m.kind);
  };
const inEdit = () => s().screen === 'detail';
/** A side of the frame is selected in corners mode: what steps to an edge. */
const onSide = () => {
  const m = s().mode;
  return m?.kind === 'corners' && sideOf(m.selected) !== null;
};

/** Each edge pushed out (Alt+arrows) or pulled in (Alt+⇧+arrows), for hints and the shortcut sheet. */
export const resizes = (out: boolean) =>
  ARROWS.map(({ edge }) => ({ command: 'mode.resize' as const, args: { edge, out } }));

export const modeCommands = defineCommands({
  'edit.pickNeutral': { title: 'Pick neutral…', enabled: inEdit, run: () => s().startMode('neutral') },
  'edit.sampleBase': { title: 'Sample the film base…', enabled: inEdit, run: () => s().startMode('base') },
  'edit.crop': { title: 'Crop mode', enabled: inEdit, run: () => s().startMode('crop') },
  'edit.corners': { title: 'Edit the frame’s corners…', enabled: inEdit, run: () => s().startMode('corners') },
  'edit.detectAgain': { title: 'Detect the frame again', enabled: inEdit, run: () => void s().detectAgain() },
  'edit.resetCrop': { title: 'Reset the crop to the detected frame', enabled: inEdit, run: () => s().resetCrop() },

  'mode.apply': { title: 'Apply', enabled: open, run: () => void s().applyMode() },
  'mode.cancel': { title: 'Cancel', enabled: open, run: () => s().cancelMode() },
  'mode.undo': { title: 'Undo in the mode', enabled: open, run: () => void s().modeUndo() },
  'mode.redo': { title: 'Redo in the mode', enabled: open, run: () => void s().modeRedo() },
  'mode.move': {
    title: 'Move the rectangle, box or corner',
    enabled: open,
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
