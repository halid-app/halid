// Opt-in updates (NFR-DIST-02), a slice of the app store: the release a
// check found, offered in a dialog. A check at start happens only when
// Preferences' Check for updates is on (NFR-PRIV-01); Help checks now. The
// app installs an update only when told to, never during an export.
import { backend } from '../backend';
import type { UpdateCheck } from '../backend/client';
import type { Screen } from '../domain/types';
import { keyLabel } from '../keys/describe';
import type { Overlay, OverlayHost } from './overlays';
import type { SliceHost } from './slice';

/** A newer release, as the dialog offers it. */
export interface UpdateOffer {
  version: string;
  notes: string | null;
}

export interface UpdatesState {
  update: UpdateOffer | null;
}

export const initialUpdates = (): UpdatesState => ({ update: null });

export interface UpdatesActions {
  /** At start, when Check for updates is on: at most once a day, quietly. */
  checkUpdatesAtStart(): Promise<void>;
  /** Help's Check for updates…: now, and say what it found. */
  checkUpdatesNow(): Promise<void>;
  /** The dialog's Install and restart. */
  installUpdate(): Promise<void>;
}

export interface UpdatesHost
  extends
    Pick<SliceHost<{ screen: Screen; overlay: Overlay }>, 'state' | 'toast'>,
    OverlayHost<'update', Partial<UpdatesState>> {
  /** Whether Preferences' Check for updates is on. */
  wanted(): boolean;
  /** Whether an export is being written. */
  exporting(): boolean;
}

const AFTER_EXPORT = 'After the export: Halid installs an update only when nothing is being written';

/** What Help says when a check it asked for finds no update. */
function checkedText(c: UpdateCheck): string | null {
  switch (c.type) {
    case 'available':
      return null;
    case 'upToDate':
    case 'notDue':
      return 'Halid is up to date';
    case 'notSetUp':
      return 'This build of Halid has no updates: it was built without the update key';
    case 'failed':
      return `Couldn’t look for updates: ${c.reason}`;
  }
}

export function updatesActions(host: UpdatesHost): UpdatesActions {
  const offer = (c: UpdateCheck) => {
    if (c.type === 'available') host.open('update', { update: { version: c.version, notes: c.notes } });
  };
  return {
    async checkUpdatesAtStart() {
      if (!host.wanted()) return;
      const from = host.state().screen;
      const found = await backend().platform.checkUpdate(false);
      // Begun meanwhile: a dialog would take a key meant for the work (Enter
      // accepts a frame). The check counts for the day, so a toast says where it is.
      const { screen, overlay } = host.state();
      if (found.type === 'available' && (overlay || screen !== from))
        return host.toast(
          `Halid ${found.version} is out · Help (${keyLabel('help.open')}) › Check for updates… installs it`,
        );
      offer(found);
    },
    async checkUpdatesNow() {
      const found = await backend().platform.checkUpdate(true);
      offer(found);
      const text = checkedText(found);
      if (text) host.toast(text);
    },
    async installUpdate() {
      if (host.exporting()) return host.toast(AFTER_EXPORT);
      try {
        await backend().platform.installUpdate();
      } catch (e) {
        // An export started while it downloaded: the app keeps it for later.
        host.toast(e === 'exporting' ? AFTER_EXPORT : `Couldn’t install the update: ${String(e)}`);
      }
    },
  };
}
