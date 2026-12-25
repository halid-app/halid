// Opt-in updates (NFR-DIST-02): looked for only when Check for updates is on (NFR-PRIV-01); never installed during an export.
import { backend } from '../backend';
import type { UpdateCheck } from '../backend/client';
import type { OverlayHost } from './overlays';
import type { SliceHost } from './slice';

export interface UpdateOffer {
  version: string;
  notes: string | null;
}

export interface UpdatesState {
  update: UpdateOffer | null;
  /** Downloaded while Halid was open, and not answered yet: its toast shows. */
  updateReady: boolean;
  /** The build has the updater's key: without it, nothing asks about updates. */
  updatable: boolean;
}

export const initialUpdates = (): UpdatesState => ({ update: null, updateReady: false, updatable: false });

export interface UpdatesActions {
  /** Quietly, at start and every hour while open: the app asks at most once a day. */
  lookForUpdates(): Promise<void>;
  /** Help's Check for updates…: now, and say what it found. */
  checkUpdatesNow(): Promise<void>;
  /** The toast's What's new: the dialog, with the notes. */
  showUpdate(): void;
  installUpdate(): Promise<void>;
}

export interface UpdatesHost
  extends Pick<SliceHost<UpdatesState>, 'set' | 'say'>, OverlayHost<'update', Partial<UpdatesState>> {
  wanted(): boolean;
  exporting(): boolean;
}

const AFTER_EXPORT = 'After the export: Halid installs an update only when nothing is being written';
const LOOK_EVERY_MS = 60 * 60 * 1000;

let watching: ReturnType<typeof setInterval> | undefined;

/** At start, then every hour while Halid is open. */
export function watchForUpdates(look: () => Promise<void>) {
  stopWatchingForUpdates();
  const quietly = () => void look().catch(() => {});
  quietly();
  watching = setInterval(quietly, LOOK_EVERY_MS);
}

export function stopWatchingForUpdates() {
  clearInterval(watching);
  watching = undefined;
}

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

const offer = (c: { version: string; notes: string | null }): UpdateOffer => ({ version: c.version, notes: c.notes });

export function updatesActions(host: UpdatesHost): UpdatesActions {
  return {
    async lookForUpdates() {
      if (!host.wanted()) return;
      const found = await backend().platform.checkUpdate(false);
      if (found.type !== 'available') return;
      try {
        await backend().platform.downloadUpdate();
      } catch (e) {
        return host.say(`Couldn’t download Halid ${found.version}: ${String(e)}`);
      }
      host.set({ update: offer(found), updateReady: true });
    },
    async checkUpdatesNow() {
      const found = await backend().platform.checkUpdate(true);
      if (found.type === 'available') host.open('update', { update: offer(found), updateReady: false });
      const text = checkedText(found);
      if (text) host.say(text);
    },
    showUpdate() {
      host.open('update', { updateReady: false });
    },
    async installUpdate() {
      if (host.exporting()) return host.say(AFTER_EXPORT);
      try {
        await backend().platform.installUpdate();
      } catch (e) {
        // An export started while it downloaded: the app keeps it for later.
        host.say(e === 'exporting' ? AFTER_EXPORT : `Couldn’t install the update: ${String(e)}`);
      }
    },
  };
}
