// Review accepts, skips, moves and takes those back; any other change to a frame is Edit's alone (FR-LAB-20).
import type { LabControl, PasteGroup } from '../backend/contract.gen';
import { correctionCommand, STEP_KEYS, STEP_NAMES, type CorrectionId } from '../domain/steps';
import { keyLabel } from '../keys/describe';
import { useApp } from '../store/app';
import { useData } from '../store/data';
import { defineCommands, type CommandSpec } from './define';

const s = () => useApp.getState();
const selecting = () => !!s().selection;
const geometry = () => {
  const d = useData.getState();
  const id = d.open?.frameIds[s().active];
  return id ? d.frames[id]?.edit.geometry : undefined;
};

type Coarse = { coarse?: boolean } | undefined;

const adjust = (k: LabControl, direction: 1 | -1): CommandSpec<Coarse> => ({
  title: `${STEP_NAMES[k]} ${direction > 0 ? '+' : '−'}`,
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
  'strip.accept': { title: 'Accept the frames on show, go to the next', run: () => void s().acceptStrip() },
  'frame.applyToRemaining': {
    title: 'Apply steps to remaining frames',
    run: () => void s().applyRemaining(),
  },
  'frame.skip': { title: 'Skip / unskip frame', run: () => s().skip() },
  'frame.copyPrevious': { title: "Copy previous frame's steps", run: () => void s().copyPrev() },
  'frame.reset': { title: 'Reset frame to auto', run: () => void s().reset() },
  'frame.resetCorrections': { title: 'Reset all but geometry', run: () => void s().resetCorrections() },
  // FR-ROLL-01, -02: Copy and Paste are the clipboard's keys (keys/clipboard.ts).
  'frame.copySettings': { title: 'Copy the frame’s settings', run: () => void s().copySettings() },
  'frame.paste': { title: 'Paste settings', run: () => void s().pasteSettings() },
  'frame.pasteChoose': { title: 'Paste settings, choose what…', run: () => s().openPaste() },
  'paste.toggle': {
    title: 'Paste this group or not',
    run: (a: { group: PasteGroup }) => s().togglePasteGroup(a.group),
  },
  'paste.confirm': { title: 'Paste', run: () => void s().pasteSettings(s().pasteChoice ?? undefined) },
  // Each frame has its own history (FR-LAB-11); right after an accept or skip moved on, that comes first.
  'frame.undo': { title: 'Undo on this frame', run: () => void s().undo() },
  'frame.redo': { title: 'Redo on this frame', run: () => void s().redo() },
  'review.undo': { title: 'Undo accept or skip', run: () => void s().undo('decision') },
  'review.redo': { title: 'Redo accept or skip', run: () => void s().redo('decision') },
  'frame.previous': { title: 'Previous frame', run: () => s().go(s().active - 1) },
  'frame.next': { title: 'Next frame', run: () => s().go(s().active + 1) },
  'frame.first': { title: 'First frame', run: () => s().go(0) },
  'frame.last': { title: 'Last frame', run: () => s().go(Number.MAX_SAFE_INTEGER) },
  'frame.nextUndecided': { title: 'Next frame not accepted or skipped', run: () => s().goNext('undecided') },
  'frame.nextCheckCrop': { title: 'Next frame marked CHECK CROP', run: () => s().goNext('checkCrop') },
  'strip.previous': { title: 'Previous strip', run: () => s().strip(-1) },
  'strip.next': { title: 'Next strip', run: () => s().strip(1) },

  // Shift extends from the active frame (FR-ROLL-03).
  'select.previous': { title: 'Select the previous frame too', run: () => s().selectBy(-1) },
  'select.next': { title: 'Select the next frame too', run: () => s().selectBy(1) },
  'select.previousStrip': { title: 'Select a strip back', run: () => s().selectStrips(-1) },
  'select.nextStrip': { title: 'Select a strip on', run: () => s().selectStrips(1) },
  'select.first': { title: 'Select to the first frame', run: () => s().selectTo(0) },
  'select.last': { title: 'Select to the last frame', run: () => s().selectTo(Number.MAX_SAFE_INTEGER) },
  // Its key is the `selection` scope's: with one frame selected, Esc is the page's.
  'select.clear': { title: 'One frame again', run: () => s().clearSelection() },
  'select.sync': {
    title: 'Sync selection',
    enabled: selecting,
    run: () => void s().syncSelection(),
  },
  // FR-GEO-08.
  'geometry.toSelection': {
    title: 'Crop and rotation to the selected frames',
    enabled: selecting,
    run: () => void s().applyGeometry('selection'),
  },
  // FR-GEO-11: the frame's placed corners for the frames detection wasn't sure of; `teach: false` stops it.
  'frame.teachRoll': {
    title: 'Use as frame reference, or stop',
    keywords: ['teach the roll'],
    enabled: () => geometry()?.corners?.origin === 'placed',
    // The core's teach_roll turns it on or off.
    run: (a: { teach: boolean }) => {
      if (a.teach !== !!geometry()?.teaches) void s().teachRoll();
    },
  },
  'geometry.toRoll': {
    title: 'Crop and rotation to every frame',
    run: () => void s().applyGeometry('roll'),
  },
});
