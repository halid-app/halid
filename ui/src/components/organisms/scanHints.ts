import type { LabControl } from '../../backend/contract.gen';
import { correctionCommand } from '../../commands/frame';
import { MOVES, resizes } from '../../commands/mode';
import { STEP_GROUPS } from '../../domain/steps';
import type { ReviewMode } from '../../domain/types';
import { act, resolveHints, type HintSpec, type KeyHint } from '../../keys/hints';
import { COARSE } from '../../keys/keymap';
import { screenScopes } from '../../keys/scopes';
import type { ModeKind } from '../../store/mode';
import { preferences } from '../../store/data';

/** A group's correction commands in pairs, + then −, as the block lays them out. */
const pairs = (group: readonly LabControl[]) =>
  group.flatMap((k) => [correctionCommand(k, 1), correctionCommand(k, -1)]);

// Accept, Prev, Skip and Auto are the frame panel's buttons in Edit.
const edit = (): HintSpec[] => [
  { keys: pairs(STEP_GROUPS.tone), block: true, label: 'D K S ±' },
  { keys: pairs(STEP_GROUPS.colour), block: true, label: 'C M Y ±' },
  { modifier: COARSE, label: `×${preferences().steps.coarseMultiplier}` },
  act('frame.accept', 'accept & next'),
  act('frame.toggleAccept', 'toggle accept'),
  act('edit.focusControls', 'controls'),
  act('edit.crop', 'crop'),
  { keys: ['edit.rotateLeft', 'edit.rotateRight'], label: 'rotate', run: 'edit.rotateRight' },
  act('edit.flip', 'flip'),
  act('edit.toggleClipping', 'clipping'),
  { keys: ['view.zoomIn', 'view.zoomOut'], label: 'zoom', run: 'view.zoomIn' },
  { keys: ['frame.previous', 'frame.next'], label: 'frame', run: 'frame.next' },
  { keys: ['edit.tab'], range: true, label: 'tabs' },
  act('view.toggleEdit', 'review'),
  act('shortcuts.toggle', 'keys'),
];

/** An open mode's keys, in the hint line under it. */
const mode = (kind: ModeKind): HintSpec[] => {
  const shift: HintSpec = { modifier: 'Shift', label: '×10' };
  const apply = (label: string) => act('mode.apply', label);
  const cancel = act('mode.cancel', 'cancel');
  switch (kind) {
    case 'crop':
      return [
        { keys: MOVES, label: 'move box' },
        { keys: resizes(true), label: 'push edge out' },
        { keys: resizes(false), label: 'pull edge in' },
        shift,
        { keys: ['mode.straighten'], label: 'straighten' },
        act('mode.orientation', 'landscape / portrait'),
        act('mode.reset', 'reset to detected'),
        apply('apply'),
        cancel,
      ];
    case 'corners':
      return [
        { keys: ['mode.nextCorner', 'mode.previousCorner'], label: 'next / previous corner' },
        { keys: MOVES, label: 'move corner' },
        shift,
        act('mode.negative', 'negative / converted'),
        act('mode.reset', 'detected corners'),
        apply('apply'),
        cancel,
      ];
    case 'base':
    case 'neutral':
      return [
        { keys: MOVES, label: 'move' },
        { keys: resizes(true), label: 'grow' },
        { keys: resizes(false), label: 'shrink' },
        shift,
        ...(kind === 'base'
          ? [
              act('mode.negative', 'negative / converted'),
              { keys: ['mode.zoomIn', 'mode.zoomOut'], label: 'zoom', run: 'mode.zoomIn' } satisfies HintSpec,
              apply('use as film base'),
            ]
          : [apply('apply')]),
        cancel,
      ];
  }
};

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
export const scanHints = (detail: boolean, reviewMode: ReviewMode, open: ModeKind | null = null): KeyHint[] =>
  open && detail
    ? resolveHints(mode(open), ['mode'])
    : detail
      ? resolveHints(edit(), screenScopes('detail'))
      : resolveHints(review(reviewMode), screenScopes('scan'));
