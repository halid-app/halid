import type { LabControl } from '../../backend/contract.gen';
import { correctionCommand } from '../../commands/frame';
import { STEP_GROUPS } from '../../domain/steps';
import type { ReviewMode } from '../../domain/types';
import { act, resolveHints, type HintSpec, type KeyHint } from '../../keys/hints';
import { COARSE } from '../../keys/keymap';
import { screenScopes } from '../../keys/scopes';
import { preferences } from '../../store/data';

/** A group's correction commands in pairs, + then −, as the block lays them out. */
const pairs = (group: readonly LabControl[]) => group.flatMap((k) => [correctionCommand(k, 1), correctionCommand(k, -1)]);

const edit = (): HintSpec[] => [
  { keys: pairs(STEP_GROUPS.tone), block: true, label: 'D K S ±' },
  { keys: pairs(STEP_GROUPS.colour), block: true, label: 'C M Y ±' },
  { modifier: COARSE, label: `×${preferences().steps.coarseMultiplier}` },
  act('frame.accept', 'accept'),
  act('frame.toggleAccept', 'toggle accept'),
  act('frame.copyPrevious', 'prev'),
  act('frame.skip', 'skip'),
  act('frame.reset', 'auto'),
  { keys: ['frame.previous', 'frame.next'], label: 'frame', run: 'frame.next' },
  { keys: ['edit.tab'], range: true, label: 'tabs' },
  act('view.toggleEdit', 'review'),
  act('view.cycleSurround', 'surround'),
  act('shortcuts.toggle', 'keys'),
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
export const scanHints = (detail: boolean, reviewMode: ReviewMode): KeyHint[] =>
  detail ? resolveHints(edit(), screenScopes('detail')) : resolveHints(review(reviewMode), screenScopes('scan'));
