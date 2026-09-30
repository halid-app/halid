import type { ReviewMode } from '../../domain/types';
import { useApp } from '../../store/app';
import type { KeyHint } from '../molecules';

/** The clickable key-hint line under Review and Edit: it doubles as the toolbar. */
export function scanHints(detail: boolean, reviewMode: ReviewMode): KeyHint[] {
  const a = useApp.getState();
  const s = () => useApp.getState();
  const next = () => s().go(s().active + 1);
  const keys = () => a.setOverlay('keys');
  if (detail)
    return [
      { k: 'Q–G', t: 'D C M Y K ±' },
      { k: '⇧', t: '×4' },
      { k: '↵', t: 'accept & next', onClick: a.accept },
      { k: 'Space', t: 'toggle accept', onClick: a.toggleAccept },
      { k: '=', t: 'prev', onClick: a.copyPrev },
      { k: 'X', t: 'skip', onClick: a.skip },
      { k: '⌫', t: 'auto', onClick: a.reset },
      { k: '← →', t: 'frame', onClick: next },
      { k: '1–9', t: 'tabs' },
      { k: 'Z', t: 'review', onClick: a.toggleEdit },
      { k: 'B', t: 'surround', onClick: a.cycleSurround },
      { k: '?', t: 'keys', onClick: keys },
    ];
  return [
    { k: '← → h l', t: 'frame', onClick: next },
    { k: '↑ ↓ j k', t: reviewMode === 'grid' ? 'strip' : 'page', onClick: () => a.strip(1) },
    { k: '↵', t: 'accept & next', onClick: a.accept },
    { k: 'Space', t: 'toggle accept', onClick: a.toggleAccept },
    { k: '⇧↵', t: 'accept strip', onClick: a.acceptStrip },
    { k: 'X', t: 'skip', onClick: a.skip },
    { k: '=', t: 'copy prev', onClick: a.copyPrev },
    { k: '⌫', t: 'auto', onClick: a.reset },
    { k: 'Z', t: 'edit', onClick: a.toggleEdit },
    { k: 'V', t: 'layout', onClick: a.cycleReviewMode },
    { k: 'B', t: 'surround', onClick: a.cycleSurround },
    { k: '?', t: 'keys', onClick: keys },
  ];
}
