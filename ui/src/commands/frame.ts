// Frame commands for Review and Edit: corrections, accepting, moving.
import { STEP_KEYS, STEP_NAMES } from '../domain/steps';
import type { StepKey } from '../domain/types';
import { useApp } from '../store/app';
import { defineCommands, type CommandSpec } from './define';

/** Shift multiplies a correction step (SPEC §5.2). */
export const COARSE_FACTOR = 4;

const s = () => useApp.getState();

type Coarse = { coarse?: boolean } | undefined;

const adjust = (k: StepKey, direction: 1 | -1): CommandSpec<Coarse> => ({
  title: `${STEP_NAMES[k]} ${direction > 0 ? '+' : '−'}`,
  run: (a) => s().step(k, direction * (a?.coarse ? COARSE_FACTOR : 1)),
});

type CorrectionId = `lab.${Lowercase<(typeof STEP_NAMES)[StepKey]>}.${'increase' | 'decrease'}`;

/** The command that steps `k` up or down, e.g. `lab.density.increase`. */
export const correctionCommand = (k: StepKey, direction: 1 | -1) =>
  `lab.${STEP_NAMES[k].toLowerCase()}.${direction > 0 ? 'increase' : 'decrease'}` as CorrectionId;

/** `lab.density.increase`, `lab.density.decrease`, … for D, C, M, Y and K. */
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
  'frame.acceptNext': { title: 'Accept and go to next frame', run: () => s().accept() },
  'frame.toggleAccept': { title: 'Toggle accepted', run: () => s().toggleAccept() },
  'strip.accept': { title: 'Accept strip, go to next strip', run: () => s().acceptStrip() },
  'frame.applyToRemaining': { title: 'Apply steps to remaining frames', run: () => s().applyRemaining() },
  'frame.skip': { title: 'Skip / unskip frame', run: () => s().skip() },
  'frame.copyPrevious': { title: "Copy previous frame's steps", run: () => s().copyPrev() },
  'frame.reset': { title: 'Reset frame to auto', run: () => s().reset() },
  'frame.previous': { title: 'Previous frame', run: () => s().go(s().active - 1) },
  'frame.next': { title: 'Next frame', run: () => s().go(s().active + 1) },
  'frame.first': { title: 'First frame', run: () => s().go(0) },
  'frame.last': { title: 'Last frame', run: () => s().go(Number.MAX_SAFE_INTEGER) },
  'strip.previous': { title: 'Previous strip', run: () => s().strip(-1) },
  'strip.next': { title: 'Next strip', run: () => s().strip(1) },
});
