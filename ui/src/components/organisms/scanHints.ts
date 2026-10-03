import type { LabControl } from '../../backend/contract.gen';
import { correctionCommand } from '../../commands/frame';
import { MOVES, resizes } from '../../commands/sampling';
import { STEP_GROUPS } from '../../domain/steps';
import type { ReviewMode } from '../../domain/types';
import { act, resolveHints, type HintSpec, type KeyHint } from '../../keys/hints';
import { COARSE } from '../../keys/keymap';
import { screenScopes } from '../../keys/scopes';
import type { Sampling } from '../../store/app';
import { preferences } from '../../store/data';

/** A group's correction commands in pairs, + then −, as the block lays them out. */
const pairs = (group: readonly LabControl[]) => group.flatMap((k) => [correctionCommand(k, 1), correctionCommand(k, -1)]);

// Accept, Prev, Skip and Auto are the frame panel's buttons in Edit.
const edit = (): HintSpec[] => [
  { keys: pairs(STEP_GROUPS.tone), block: true, label: 'D K S ±' },
  { keys: pairs(STEP_GROUPS.colour), block: true, label: 'C M Y ±' },
  { modifier: COARSE, label: `×${preferences().steps.coarseMultiplier}` },
  act('frame.accept', 'accept'),
  act('frame.toggleAccept', 'toggle accept'),
  act('edit.focusControls', 'controls'),
  { keys: ['edit.rotateLeft', 'edit.rotateRight'], label: 'rotate', run: 'edit.rotateRight' },
  act('edit.flip', 'flip'),
  act('edit.toggleClipping', 'clipping'),
  { keys: ['frame.previous', 'frame.next'], label: 'frame', run: 'frame.next' },
  { keys: ['edit.tab'], range: true, label: 'tabs' },
  act('view.toggleEdit', 'review'),
  act('shortcuts.toggle', 'keys'),
];

/** An open sampler's keys, in the hint line under it. */
const sampling = (kind: Sampling['kind']): HintSpec[] => [
  { keys: MOVES, label: 'move' },
  { keys: resizes(true), label: 'grow' },
  { keys: resizes(false), label: 'shrink' },
  { modifier: 'Shift', label: '×10' },
  ...(kind === 'base'
    ? [
        act('sampling.negative', 'negative / converted'),
        { keys: ['sampling.zoomIn', 'sampling.zoomOut'], label: 'zoom', run: 'sampling.zoomIn' } satisfies HintSpec,
        act('sampling.apply', 'use as film base'),
      ]
    : [act('sampling.apply', 'apply')]),
  act('sampling.cancel', 'cancel'),
];

const review = (mode: ReviewMode): HintSpec[] => [
  { keys: ['frame.previous', 'frame.next'], label: 'frame', run: 'frame.next' },
  { keys: ['strip.previous', 'strip.next'], label: mode === 'grid' ? 'strip' : 'page', run: 'strip.next' },
  act('frame.accept', 'accept'),
  act('frame.toggleAccept', 'toggle accept'),
  act('strip.accept', 'accept strip'),
  act('frame.skip', 'skip'),
  act('frame.copyPrevious', 'copy prev'),
  act('frame.reset', 'auto'),
  act('view.toggleEdit', 'edit'),
  act('review.cycleLayout', 'layout'),
  act('view.cycleSurround', 'surround'),
  act('shortcuts.toggle', 'keys'),
];

/** The clickable key-hint line under Review and Edit: it doubles as the toolbar. */
export const scanHints = (detail: boolean, reviewMode: ReviewMode, open: Sampling | null = null): KeyHint[] =>
  open && detail
    ? resolveHints(sampling(open.kind), ['sampling'])
    : detail
      ? resolveHints(edit(), screenScopes('detail'))
      : resolveHints(review(reviewMode), screenScopes('scan'));
