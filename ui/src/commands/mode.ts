// Keys for Edit's modes (SPEC §10.2, §7.4): the base eyedropper, Pick
// neutral, crop mode and the frame's corners. ↵ applies and Esc cancels,
// never accepting the frame. The arrows move the rectangle, the box or the
// selected corner (⇧ ten times as far); Alt+arrows push an edge out and
// Alt+⇧+arrows pull it in; ⌫ goes back to the detected frame or corners;
// Tab chooses a corner; `N` shows the capture as the negative or converted;
// `Ctrl = −` zooms the eyedropper; `,` `.` straighten and `O` turns the
// crop between landscape and portrait.
import type { Edge } from '../domain/region';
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

/** The arrows' moves, for hints and the shortcut sheet. */
export const MOVES = [
  { command: 'mode.move', args: { dx: -1, dy: 0 } },
  { command: 'mode.move', args: { dx: 1, dy: 0 } },
  { command: 'mode.move', args: { dx: 0, dy: -1 } },
  { command: 'mode.move', args: { dx: 0, dy: 1 } },
] as const;

const EDGES = ['left', 'right', 'up', 'down'] as const satisfies readonly Edge[];

/** Each edge pushed out (Alt+arrows) or pulled in (Alt+⇧+arrows), for hints and the shortcut sheet. */
export const resizes = (out: boolean) =>
  EDGES.map((edge) => ({ command: 'mode.resize' as const, args: { edge, out } }));

export const modeCommands = defineCommands({
  'edit.pickNeutral': { title: 'Pick neutral…', enabled: inEdit, run: () => s().startMode('neutral') },
  'edit.sampleBase': { title: 'Sample the film base…', enabled: inEdit, run: () => s().startMode('base') },
  'edit.crop': { title: 'Crop mode', enabled: inEdit, run: () => s().startMode('crop') },
  'edit.corners': { title: 'Edit the frame’s corners…', enabled: inEdit, run: () => s().startMode('corners') },
  'edit.detectAgain': { title: 'Detect the frame again', enabled: inEdit, run: () => void s().detectAgain() },
  'edit.resetCrop': { title: 'Reset the crop to the detected frame', enabled: inEdit, run: () => s().resetCrop() },

  'mode.apply': { title: 'Apply', enabled: open, run: () => void s().applyMode() },
  'mode.cancel': { title: 'Cancel', enabled: open, run: () => s().cancelMode() },
  'mode.move': {
    title: 'Move the rectangle, box or corner',
    enabled: open,
    run: (a: { dx: number; dy: number; far?: boolean }) => s().modeMove(a.dx, a.dy, !!a.far),
  },
  'mode.resize': {
    title: 'Push an edge out or pull it in',
    enabled: kind('base', 'neutral', 'crop'),
    run: (a: { edge: Edge; out: boolean }) => s().modeResize(a.edge, a.out),
  },
  'mode.reset': { title: 'Back to the detected frame', enabled: kind('crop', 'corners'), run: () => s().modeReset() },
  'mode.nextCorner': { title: 'Next corner', enabled: kind('corners'), run: () => s().modeNextCorner(1) },
  'mode.previousCorner': { title: 'Previous corner', enabled: kind('corners'), run: () => s().modeNextCorner(-1) },
  'mode.negative': { title: 'Negative ↔ converted', enabled: kind('base', 'corners'), run: () => s().toggleNegative() },
  // The base eyedropper zooms the capture; Pick neutral, the frame.
  'mode.zoomIn': {
    title: 'Zoom in',
    enabled: kind('base', 'neutral'),
    run: () => (s().mode?.kind === 'base' ? s().zoomMode(true) : s().zoomStep(true)),
  },
  'mode.zoomOut': {
    title: 'Zoom out',
    enabled: kind('base', 'neutral'),
    run: () => (s().mode?.kind === 'base' ? s().zoomMode(false) : s().zoomStep(false)),
  },
  'mode.straighten': {
    title: 'Straighten',
    enabled: kind('crop'),
    run: (a: { clockwise: boolean; coarse?: boolean }) => void s().straightenInMode(a.clockwise, !!a.coarse),
  },
  'mode.orientation': {
    title: 'Landscape ↔ portrait',
    enabled: kind('crop'),
    run: () => void s().swapOrientation(),
  },
});
