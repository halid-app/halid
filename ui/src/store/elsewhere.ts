// A scan's files changed on another computer while it had changes to save here (FR-DATA-09): the core asks, this shows it.
import type { ScanId } from '../backend/contract.gen';
import { useData } from './data';
import type { OverlayActions, OverlayState } from './overlays';
import type { SliceHost } from './slice';

export interface ElsewhereActions {
  /** The first scan asked about: its changes written over what was saved there. */
  keepMine(): Promise<void>;
  /** The first scan asked about, read again: its changes not saved go. */
  takeTheirs(): Promise<void>;
}

export function elsewhereActions(host: SliceHost<OverlayState>): ElsewhereActions {
  const answer = (type: 'keepMine' | 'takeTheirs') => async () => {
    const scan: ScanId | undefined = useData.getState().changedElsewhere[0];
    if (scan) await host.send({ type, scan });
  };
  return { keepMine: answer('keepMine'), takeTheirs: answer('takeTheirs') };
}

/** Asked as each scan comes, over whatever is open; gone once none is left. Esc leaves it for the next focus. */
export function watchElsewhere(app: { getState(): OverlayState & OverlayActions }) {
  useData.subscribe((d, prev) => {
    const s = app.getState();
    const showing = s.overlay === 'changedElsewhere';
    if (d.changedElsewhere.length > prev.changedElsewhere.length && !showing) s.openOverlay('changedElsewhere');
    if (!d.changedElsewhere.length && showing) s.closeOverlay();
  });
}

/** Back in the window, a question left open is asked again. */
export function askAgain(app: { getState(): OverlayState & OverlayActions }) {
  const s = app.getState();
  if (useData.getState().changedElsewhere.length && s.overlay !== 'changedElsewhere') s.openOverlay('changedElsewhere');
}
