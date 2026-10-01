import type { ReviewMode } from '../../domain/types';
import { act, resolveHints, type HintSpec, type KeyHint } from '../../keys/hints';
import { COARSE } from '../../keys/keymap';
import { screenScopes } from '../../keys/scopes';
import { preferences } from '../../store/data';

const CORRECTIONS = [
  'lab.density.increase',
  'lab.density.decrease',
  'lab.cyan.increase',
  'lab.cyan.decrease',
  'lab.magenta.increase',
  'lab.magenta.decrease',
  'lab.yellow.increase',
  'lab.yellow.decrease',
  'lab.contrast.increase',
  'lab.contrast.decrease',
] as const;

const edit = (): HintSpec[] => [
  { keys: CORRECTIONS, range: true, label: 'D C M Y K ±' },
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
