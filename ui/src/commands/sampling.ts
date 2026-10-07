// Keys for an open sampler (SPEC §10.2): the base eyedropper and Pick
// neutral. ↵ applies and Esc cancels, never accepting the frame; the arrows
// move the rectangle (⇧ ten times as far), Alt+arrows grow an edge and
// Alt+⇧+arrows shrink it; the eyedropper's `N` and `Ctrl = −` turn its view
// between negative and converted, and zoom it.
import type { Edge } from '../domain/region';
import { useApp } from '../store/app';
import { defineCommands } from './define';

/** The arrows' moves, for hints and the shortcut sheet. */
export const MOVES = [
  { command: 'sampling.move', args: { dx: -1, dy: 0 } },
  { command: 'sampling.move', args: { dx: 1, dy: 0 } },
  { command: 'sampling.move', args: { dx: 0, dy: -1 } },
  { command: 'sampling.move', args: { dx: 0, dy: 1 } },
] as const;

const EDGES = ['left', 'right', 'up', 'down'] as const satisfies readonly Edge[];

/** Each edge grown (Alt+arrows) or shrunk (Alt+⇧+arrows), for hints and the shortcut sheet. */
export const resizes = (out: boolean) =>
  EDGES.map((edge) => ({ command: 'sampling.resize' as const, args: { edge, out } }));

const s = () => useApp.getState();

const open = () => !!s().sampling;
const eyedropper = () => s().sampling?.kind === 'base';

export const samplingCommands = defineCommands({
  'edit.pickNeutral': {
    title: 'Pick neutral…',
    enabled: () => s().screen === 'detail',
    run: () => s().startSampling('neutral'),
  },
  'edit.sampleBase': {
    title: 'Sample the film base…',
    enabled: () => s().screen === 'detail',
    run: () => s().startSampling('base'),
  },
  'sampling.apply': { title: 'Apply', enabled: open, run: () => void s().applySampling() },
  'sampling.cancel': { title: 'Cancel', enabled: open, run: () => s().cancelSampling() },
  'sampling.move': {
    title: 'Move the rectangle',
    enabled: open,
    run: (a: { dx: number; dy: number; far?: boolean }) => s().moveRegion(a.dx, a.dy, !!a.far),
  },
  'sampling.resize': {
    title: 'Grow or shrink the rectangle',
    enabled: open,
    run: (a: { edge: Edge; out: boolean }) => s().resizeRegion(a.edge, a.out),
  },
  'sampling.negative': { title: 'Negative ↔ converted', enabled: eyedropper, run: () => s().toggleNegative() },
  'sampling.zoomIn': { title: 'Zoom in', enabled: eyedropper, run: () => s().zoomSampling(true) },
  'sampling.zoomOut': { title: 'Zoom out', enabled: eyedropper, run: () => s().zoomSampling(false) },
});
