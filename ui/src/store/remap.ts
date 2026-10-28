// Preferences' Keys (FR-KEY-06), a slice of the app store: the action chosen
// in the list, the search, a key being captured, and why the last one
// couldn't be taken. It opens over Preferences, to go back to
// (store/overlays.ts). The rules are keys/remap.ts's; the overrides are the
// core's to keep (keymap.json), sent whole on every change.
import { backend } from '../backend';
import type { KeyOverride, Reply, Request } from '../backend/contract.gen';
import { baseName } from '../lib/paths';
import { parseKeys } from '../keys/chord';
import { captureNextKey } from '../keys/capture';
import { activeKeymap } from '../keys/keymap';
import {
  captured,
  importable,
  keyGroups,
  refusal,
  refusalText,
  shipped,
  withKeys,
  withPresetKeys,
  type KeyRow,
} from '../keys/remap';
import { preferences, useData } from './data';
import type { Messages } from './messages';
import type { OverlayHost } from './overlays';

export interface RemapState {
  /** While the Keys dialog is open. */
  remap: {
    /** The row chosen, in the list as the search leaves it. */
    hi: number;
    q: string;
    /** Waiting for the chosen action's new key. */
    capturing: boolean;
    /** Why the last key pressed couldn't be taken. */
    note: string | null;
  } | null;
}

export const initialRemap = (): RemapState => ({ remap: null });

export interface RemapActions {
  /** Open the Keys dialog, over Preferences when it was opened there. */
  openRemap(): void;
  moveRemap(by: number): void;
  chooseRemap(hi: number): void;
  setRemapQuery(q: string): void;
  /** Wait for the chosen action's new key: it replaces the action's keys. */
  changeKey(): void;
  /** The chosen action's keys back to the preset's. */
  resetKey(): void;
  /** Every action's keys back to the preset's. */
  resetAllKeys(): Promise<void>;
  exportKeys(): Promise<void>;
  /** Take a key map from a file: it replaces the user's changes. */
  importKeys(): Promise<void>;
}

/** What the Keys dialog needs from the app store it lives in. */
export interface RemapHost extends OverlayHost<'keymap', Partial<RemapState>> {
  state(): RemapState;
  set(p: Partial<RemapState>): void;
  send(command: Request, messages?: Messages): Promise<Reply | null>;
  toast(msg: string): void;
}

const overrides = () => useData.getState().keymap;

/** The rows the dialog lists now. */
const remapRows = (q: string): KeyRow[] => keyGroups(preferences().keys, overrides(), q).flatMap((g) => g.rows);

// Waiting for a key ends when the dialog closes or another row is chosen.
let waiting: (() => void) | null = null;
const stopWaiting = () => {
  waiting?.();
  waiting = null;
};

/** The key waited for goes with the dialog, however it closes. */
export function watchRemap(app: { subscribe(listener: (s: RemapState) => void): unknown }) {
  app.subscribe((s) => {
    if (!s.remap) stopWaiting();
  });
}

export function remapActions(host: RemapHost): RemapActions {
  const update = (p: Partial<NonNullable<RemapState['remap']>>) => {
    const remap = host.state().remap;
    if (remap) host.set({ remap: { ...remap, ...p } });
  };
  /** Choosing changes nothing but the row, and stops waiting for a key. */
  const choose = (p: { hi?: number; q?: string }) => {
    stopWaiting();
    update({ ...p, capturing: false, note: null });
  };
  const chosen = () => {
    const remap = host.state().remap;
    return remap ? remapRows(remap.q)[remap.hi] : undefined;
  };
  const send = (next: KeyOverride[]) => host.send({ type: 'setKeyMap', overrides: next });
  return {
    openRemap() {
      host.open('keymap', { remap: { hi: 0, q: '', capturing: false, note: null } });
    },
    moveRemap(by) {
      const remap = host.state().remap;
      if (!remap) return;
      const n = remapRows(remap.q).length;
      choose({ hi: Math.max(0, Math.min(n - 1, remap.hi + by)) });
    },
    chooseRemap(hi) {
      choose({ hi });
    },
    setRemapQuery(q) {
      choose({ q, hi: 0 });
    },
    changeKey() {
      const row = chosen();
      if (!row) return;
      stopWaiting();
      update({ capturing: true, note: null });
      waiting = captureNextKey((chord) => {
        waiting = null;
        update({ capturing: false });
        if (!chord) return;
        const text = captured(chord);
        if (!text) return update({ note: refusalText({ type: 'unnamed' }, null) });
        const keys = parseKeys(text);
        const name = preferences().keys;
        if (!shipped(name, row.action, [keys])) {
          const why = refusal(activeKeymap(), row.action, keys);
          if (why) return update({ note: refusalText(why, keys) });
        }
        void send(withKeys(overrides(), name, row.action, [text]));
      });
    },
    resetKey() {
      const row = chosen();
      if (row?.changed) void send(withPresetKeys(overrides(), preferences().keys, row.action));
    },
    async resetAllKeys() {
      if (await send(withPresetKeys(overrides(), preferences().keys, null)))
        host.toast('Every key back to the preset’s');
    },
    async exportKeys() {
      const path = await backend().platform.chooseKeyMapToSave();
      if (!path) return;
      if (await host.send({ type: 'exportKeyMap', path })) host.toast(`Key map exported to ${baseName(path)}`);
    },
    async importKeys() {
      const path = await backend().platform.chooseKeyMap();
      if (!path) return;
      const reply = await host.send({ type: 'readKeyMap', path });
      if (reply?.type !== 'keyMap') return;
      const { kept, skipped } = importable(reply.overrides);
      if (!(await send(kept))) return;
      const changes = `${kept.length} change${kept.length === 1 ? '' : 's'}`;
      host.toast(
        skipped.length
          ? `Key map imported: ${changes}; ${skipped.length} skipped, for keys this app doesn’t have or has taken`
          : `Key map imported: ${changes}`,
      );
    },
  };
}
