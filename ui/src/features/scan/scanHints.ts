import type { FilmType, LabControl } from '../../backend/contract.gen';
import { resizes } from '../../commands/mode';
import { REVIEW_PAGES } from '../../domain/ranges';
import { FAR } from '../../domain/region';
import { correctionCommand, isInactive, STEP_GROUPS } from '../../domain/steps';
import type { ReviewMode } from '../../domain/types';
import { act, resolveHints, type HintSpec, type KeyHint } from '../../keys/hints';
import { COARSE } from '../../keys/keymap';
import { SCREEN_SCOPES } from '../../keys/scopes';
import type { ModeKind } from '../../store/mode';
import { preferences } from '../../store/data';

/** A group's steps the film has, in pairs, + then −, as the block lays them out: none on B&W's COLOUR. */
const block = (group: readonly LabControl[], film: FilmType): HintSpec[] => {
  const on = group.filter((k) => !isInactive(film, k));
  if (!on.length) return [];
  const keys = on.flatMap((k) => [correctionCommand(k, 1), correctionCommand(k, -1)]);
  return [{ keys, block: true, label: `${on.map((k) => k.toUpperCase()).join(' ')} ±` }];
};

// Accept, Prev steps, Skip and Reset are the frame panel's buttons in Edit, so a narrow window drops accept before frame and undo. `controls`: Tab has some to go to; `steps`: the sidebar is hidden, so the Lab tab's buttons don't print them, and the line stays the same from tab to tab; `filmstrip`: the window has room for it.
const edit = (controls: boolean, film: FilmType, steps: boolean, filmstrip: boolean): HintSpec[] => [
  ...(steps ? [...block(STEP_GROUPS.tone, film), ...block(STEP_GROUPS.colour, film)] : []),
  { modifier: COARSE, label: `×${preferences().steps.coarseMultiplier}` },
  { keys: ['frame.previous', 'frame.next'], label: 'frame', run: 'frame.next' },
  act('frame.undo', 'undo'),
  act('frame.accept', 'accept & next'),
  act('frame.toggleAccept', 'toggle accept'),
  // Held, not clicked: a click would leave it showing.
  { keys: ['view.before'], label: 'hold: before' },
  // What's round the picture, with the before view: the keys that give it room.
  act('edit.toggleSidebar', 'sidebar'),
  ...(filmstrip ? [act('edit.toggleFilmstrip', 'filmstrip')] : []),
  ...(controls ? [act('edit.focusControls', 'controls')] : []),
  act('edit.crop', 'crop'),
  act('edit.corners', 'corners'),
  { keys: ['edit.rotateLeft', 'edit.rotateRight'], label: 'rotate', run: 'edit.rotateRight' },
  act('edit.flip', 'flip'),
  act('edit.toggleClipping', 'clipping'),
  { keys: ['view.zoomIn', 'view.zoomOut'], label: 'zoom', run: 'view.zoomIn' },
  { keys: ['edit.tab'], range: true, label: 'tabs' },
  act('view.toggleEdit', 'review'),
  act('shortcuts.toggle', 'keys'),
];

/** An open mode's keys, in the hint line under it. */
const mode = (kind: ModeKind): HintSpec[] => {
  const coarse: HintSpec = { modifier: COARSE, label: `×${FAR}` };
  const apply = (label: string) => act('mode.apply', label);
  const cancel = act('mode.cancel', 'cancel');
  switch (kind) {
    case 'crop':
      return [
        { keys: ['mode.move'], label: 'move box' },
        { keys: resizes(true), label: 'push edge out' },
        { keys: resizes(false), label: 'pull edge in' },
        coarse,
        { keys: ['mode.straighten'], label: 'straighten' },
        act('mode.reset', 'reset to detected'),
        apply('apply'),
        cancel,
      ];
    case 'corners':
      return [
        { keys: ['mode.nextCorner', 'mode.previousCorner'], label: 'corner / side' },
        { keys: ['mode.move'], label: 'move a pixel' },
        coarse,
        { keys: ['mode.edgeOut', 'mode.edgeIn'], label: 'next edge', run: 'mode.edgeOut' },
        { keys: ['mode.zoomIn', 'mode.zoomOut'], label: 'zoom', run: 'mode.zoomIn' },
        act('mode.negative', 'negative / converted'),
        act('mode.reset', 'reset to detected'),
        apply('apply'),
        cancel,
      ];
    case 'base':
    case 'neutral':
      return [
        { keys: ['mode.move'], label: 'move' },
        { keys: resizes(true), label: 'grow' },
        { keys: resizes(false), label: 'shrink' },
        coarse,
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

// With several frames selected, accept, toggle and skip take them all (FR-ROLL-03). The decisions come first, so a narrow window keeps them.
const review = (mode: ReviewMode, selected: number): HintSpec[] => {
  const all = selected > 1 ? ` ${selected}` : '';
  return [
    { keys: ['frame.previous', 'frame.next'], label: 'frame', run: 'frame.next' },
    { keys: ['strip.previous', 'strip.next'], label: mode === 'grid' ? 'strip' : 'page', run: 'strip.next' },
    { ...act('frame.accept', `accept${all}`), strong: true },
    { ...act('frame.skip', `skip${all}`), strong: true },
    ...(selected > 1 ? [act('select.clear', 'one frame')] : []),
    act('view.toggleEdit', 'edit'),
    act('frame.nextUndecided', 'next to decide'),
    act('strip.accept', REVIEW_PAGES[mode].accept),
    act('frame.toggleAccept', selected > 1 ? `toggle${all}` : 'toggle accept'),
    act('review.cycleLayout', 'layout'),
    act('view.cycleSurround', 'surround'),
    ...(selected > 1
      ? []
      : [{ keys: ['select.previous', 'select.next'], label: 'select', run: 'select.next' } as const]),
    { keys: ['view.before'], label: 'hold: before' },
    act('shortcuts.toggle', 'keys'),
  ];
};

/** The clickable key-hint line under Review and Edit: it doubles as the toolbar. */
export const scanHints = (
  detail: boolean,
  reviewMode: ReviewMode,
  open: ModeKind | null = null,
  controls = true,
  selected = 1,
  film: FilmType = 'c41',
  steps = true,
  filmstrip = true,
): KeyHint[] =>
  open && detail
    ? resolveHints(mode(open), ['mode'])
    : detail
      ? resolveHints(edit(controls, film, steps, filmstrip), SCREEN_SCOPES.detail)
      : resolveHints(review(reviewMode, selected), SCREEN_SCOPES.scan);
