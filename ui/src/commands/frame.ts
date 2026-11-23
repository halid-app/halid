// Frame commands for Review and Edit: corrections, accepting, moving, undo.
// The backend applies them (halid-state); the step sizes, and what Shift
// multiplies them by, are its preferences. Review accepts, skips and moves;
// a change to a frame's settings, or an undo, is Edit's alone (FR-LAB-20).
import type { LabControl, PasteGroup } from '../backend/contract.gen';
import { correctionCommand, STEP_KEYS, STEP_NAMES, type CorrectionId } from '../domain/steps';
import { keyLabel } from '../keys/describe';
import { useApp } from '../store/app';
import { useData } from '../store/data';
import { defineCommands, type CommandSpec } from './define';

const s = () => useApp.getState();
const selecting = () => !!s().selection;
/** The active frame's corners were placed by hand. */
const placed = () => {
  const d = useData.getState();
  const id = d.open?.frameIds[s().active];
  return (id && d.frames[id]?.edit.geometry.corners?.origin) === 'placed';
};
/** A frame's settings change only in Edit (FR-LAB-20), whatever asks: a key, the palette, a hint, the clipboard. */
const inEdit = () => s().screen === 'detail';

type Coarse = { coarse?: boolean } | undefined;

const adjust = (k: LabControl, direction: 1 | -1): CommandSpec<Coarse> => ({
  title: `${STEP_NAMES[k]} ${direction > 0 ? '+' : '−'}`,
  enabled: inEdit,
  run: (a, ctx) => s().step(k, direction, !!a?.coarse, !!ctx.repeat),
});

/** `lab.density.increase`, `lab.density.decrease`, … for D, C, M, Y, K and S. */
const correctionCommands = Object.fromEntries(
  STEP_KEYS.flatMap((k) => [
    [correctionCommand(k, 1), adjust(k, 1)],
    [correctionCommand(k, -1), adjust(k, -1)],
  ]),
) as Record<CorrectionId, CommandSpec<Coarse>>;

export const frameCommands = defineCommands({
  ...correctionCommands,

  'review.pointToEdit': {
    title: 'Changes are made in Edit',
    // Review never edits: the keys that change a frame point to Edit instead, naming its key.
    run: (): void =>
      s().toast(`Review — press ${keyLabel('view.toggleEdit', ['scan'])} to edit frame ${s().active + 1}`),
  },
  'frame.accept': { title: 'Accept frame', run: () => s().accept() },
  'frame.toggleAccept': { title: 'Toggle accepted', run: () => s().toggleAccept() },
  'strip.accept': { title: 'Accept strip, go to next strip', run: () => void s().acceptStrip() },
  'frame.applyToRemaining': {
    title: 'Apply steps to remaining frames',
    enabled: inEdit,
    run: () => void s().applyRemaining(),
  },
  'frame.skip': { title: 'Skip / unskip frame', run: () => s().skip() },
  'frame.copyPrevious': { title: "Copy previous frame's steps", enabled: inEdit, run: () => s().copyPrev() },
  'frame.reset': { title: 'Reset frame to auto', enabled: inEdit, run: () => s().reset() },
  'frame.resetCorrections': { title: 'Reset all but geometry', enabled: inEdit, run: () => s().resetCorrections() },
  // FR-ROLL-01, -02: Copy and Paste are the clipboard's keys (keys/clipboard.ts).
  'frame.copySettings': { title: 'Copy the frame’s settings', run: () => void s().copySettings() },
  'frame.paste': { title: 'Paste settings', enabled: inEdit, run: () => void s().pasteSettings() },
  'frame.pasteChoose': { title: 'Paste settings, choose what…', enabled: inEdit, run: () => s().openPaste() },
  'paste.toggle': {
    title: 'Paste this group or not',
    run: (a: { group: PasteGroup }) => s().togglePasteGroup(a.group),
  },
  'paste.confirm': { title: 'Paste', enabled: inEdit, run: () => void s().pasteSettings(s().pasteChoice ?? undefined) },
  // Each frame has its own history (FR-LAB-11).
  'frame.undo': { title: 'Undo on this frame', enabled: inEdit, run: () => void s().undo() },
  'frame.redo': { title: 'Redo on this frame', enabled: inEdit, run: () => void s().redo() },
  'frame.previous': { title: 'Previous frame', run: () => s().go(s().active - 1) },
  'frame.next': { title: 'Next frame', run: () => s().go(s().active + 1) },
  'frame.first': { title: 'First frame', run: () => s().go(0) },
  'frame.last': { title: 'Last frame', run: () => s().go(Number.MAX_SAFE_INTEGER) },
  'strip.previous': { title: 'Previous strip', run: () => s().strip(-1) },
  'strip.next': { title: 'Next strip', run: () => s().strip(1) },

  // Several frames (FR-ROLL-03): Shift extends from the active frame.
  'select.previous': { title: 'Select the previous frame too', run: () => s().selectBy(-1) },
  'select.next': { title: 'Select the next frame too', run: () => s().selectBy(1) },
  'select.previousStrip': { title: 'Select a strip back', run: () => s().selectStrips(-1) },
  'select.nextStrip': { title: 'Select a strip on', run: () => s().selectStrips(1) },
  'select.first': { title: 'Select to the first frame', run: () => s().selectTo(0) },
  'select.last': { title: 'Select to the last frame', run: () => s().selectTo(Number.MAX_SAFE_INTEGER) },
  // With one frame selected, Esc is the page's.
  'select.clear': { title: 'One frame again', enabled: selecting, run: () => s().clearSelection() },
  'select.sync': {
    title: 'Sync selection',
    enabled: () => inEdit() && selecting(),
    run: () => void s().syncSelection(),
  },
  // FR-GEO-08.
  'geometry.toSelection': {
    title: 'Crop and rotation to the selected frames',
    enabled: () => inEdit() && selecting(),
    run: () => void s().applyGeometry('selection'),
  },
  // FR-GEO-11: the frame's placed corners for the frames detection wasn't sure of.
  'frame.teachRoll': {
    title: 'Use the frame’s corners for frames to check',
    enabled: () => inEdit() && placed(),
    run: () => void s().teachRoll(),
  },
  'geometry.toRoll': {
    title: 'Crop and rotation to every frame',
    enabled: inEdit,
    run: () => void s().applyGeometry('roll'),
  },
});
