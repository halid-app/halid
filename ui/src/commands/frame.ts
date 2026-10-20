// Frame commands for Review and Edit: corrections, accepting, moving, undo.
// The backend applies them (halid-state); the step sizes, and what Shift
// multiplies them by, are its preferences.
import type { LabControl, PasteGroup } from '../backend/contract.gen';
import { STEP_KEYS, STEP_NAMES } from '../domain/steps';
import { useApp } from '../store/app';
import { defineCommands, type CommandSpec } from './define';

const s = () => useApp.getState();

type Coarse = { coarse?: boolean } | undefined;

const adjust = (k: LabControl, direction: 1 | -1): CommandSpec<Coarse> => ({
  title: `${STEP_NAMES[k]} ${direction > 0 ? '+' : '−'}`,
  run: (a, ctx) => s().step(k, direction, !!a?.coarse, !!ctx.repeat),
});

type CorrectionId = `lab.${Lowercase<(typeof STEP_NAMES)[LabControl]>}.${'increase' | 'decrease'}`;

/** The command that steps `k` up or down, e.g. `lab.density.increase`. */
export const correctionCommand = (k: LabControl, direction: 1 | -1) =>
  `lab.${STEP_NAMES[k].toLowerCase()}.${direction > 0 ? 'increase' : 'decrease'}` as CorrectionId;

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
    title: 'Corrections are made in Edit',
    // Review never edits: the correction keys point to Edit instead.
    run: () => s().toast(`Review — press Z to edit frame ${s().active + 1}`),
  },
  'frame.accept': { title: 'Accept frame', run: () => s().accept() },
  'frame.toggleAccept': { title: 'Toggle accepted', run: () => s().toggleAccept() },
  'strip.accept': { title: 'Accept strip, go to next strip', run: () => void s().acceptStrip() },
  'frame.applyToRemaining': { title: 'Apply steps to remaining frames', run: () => void s().applyRemaining() },
  'frame.skip': { title: 'Skip / unskip frame', run: () => s().skip() },
  'frame.copyPrevious': { title: "Copy previous frame's steps", run: () => s().copyPrev() },
  'frame.reset': { title: 'Reset frame to auto', run: () => s().reset() },
  'frame.resetCorrections': { title: 'Reset all but geometry', run: () => s().resetCorrections() },
  // FR-ROLL-01, -02: Copy and Paste are the clipboard's keys (keys/clipboard.ts).
  'frame.copySettings': { title: 'Copy the frame’s settings', run: () => void s().copySettings() },
  'frame.paste': { title: 'Paste settings', run: () => void s().pasteSettings() },
  'frame.pasteChoose': { title: 'Paste settings, choose what…', run: () => s().openPaste() },
  'paste.toggle': {
    title: 'Paste this group or not',
    run: (a: { group: PasteGroup }) => s().togglePasteGroup(a.group),
  },
  'paste.confirm': { title: 'Paste', run: () => void s().pasteSettings(s().pasteChoice ?? undefined) },
  // Each frame has its own history (FR-LAB-11).
  'frame.undo': { title: 'Undo on this frame', run: () => void s().undo() },
  'frame.redo': { title: 'Redo on this frame', run: () => void s().redo() },
  'frame.previous': { title: 'Previous frame', run: () => s().go(s().active - 1) },
  'frame.next': { title: 'Next frame', run: () => s().go(s().active + 1) },
  'frame.first': { title: 'First frame', run: () => s().go(0) },
  'frame.last': { title: 'Last frame', run: () => s().go(Number.MAX_SAFE_INTEGER) },
  'strip.previous': { title: 'Previous strip', run: () => s().strip(-1) },
  'strip.next': { title: 'Next strip', run: () => s().strip(1) },
});
