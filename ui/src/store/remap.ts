// Preferences' Keys (FR-KEY-06): the rules are keys/remap.ts's; the core keeps the overrides (keymap.json), sent whole on every change.
import { backend } from '../backend';
import type { KeyOverride } from '../backend/contract.gen';
import { PRESET_NAMES } from '../domain/controls';
import { baseName } from '../lib/paths';
import { clampIndex } from '../lib/lists';
import { parseKeys } from '../keys/chord';
import { captureNextKey } from '../keys/capture';
import { activeKeymap } from '../keys/keymap';
import {
  captured,
  importable,
  keyGroups,
  overridesText,
  refusal,
  refusalText,
  shipped,
  withKeys,
  withPresetKeys,
  type KeyRow,
} from '../keys/remap';
import type { useApp } from './app';
import { preferences, useData } from './data';
import type { OverlayHost } from './overlays';
import type { SliceHost } from './slice';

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
  replacing: Replacing | null;
}

/** A change to every key at once, asked first: the key map it leaves. */
export interface Replacing {
  next: KeyOverride[];
  /** The key map imported; none: back to the preset. */
  file: string | null;
  /** What the file has that this version can't take. */
  skipped: KeyOverride[];
}

export const initialRemap = (): RemapState => ({ remap: null, replacing: null });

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
  /** Asks first: the preset's keys, every one. */
  resetAllKeys(): void;
  exportKeys(): Promise<void>;
  /** Take a key map from a file: it replaces the user's changes, so it asks first when there are any. */
  importKeys(): Promise<void>;
  /** What was asked: the key map replaced. */
  replaceKeys(): Promise<void>;
}

export interface RemapHost extends SliceHost<RemapState>, OverlayHost<'keymap' | 'replaceKeys', Partial<RemapState>> {
  /** The overlay on show closes: back to the one under it. */
  back(): void;
}

const overrides = () => useData.getState().keymap;

const remapRows = (q: string): KeyRow[] => keyGroups(preferences().keys, overrides(), q).flatMap((g) => g.rows);

let waiting: (() => void) | null = null;
const stopWaiting = () => {
  waiting?.();
  waiting = null;
};

/** The key waited for goes with the dialog, however it closes. */
export function watchRemap(app: typeof useApp) {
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
  const replace = async ({ next, file, skipped }: Replacing) => {
    if (!(await send(next))) return;
    if (!file) return host.toast(`Every key back to the ${PRESET_NAMES[preferences().keys]} preset’s`);
    const changes = `${next.length} change${next.length === 1 ? '' : 's'}`;
    host.toast(
      skipped.length
        ? `Key map imported: ${changes} · left out, as this version lacks the action or its key is taken: ${overridesText(skipped)}`
        : `Key map imported: ${changes}`,
    );
  };
  return {
    openRemap() {
      host.open('keymap', { remap: { hi: 0, q: '', capturing: false, note: null } });
    },
    moveRemap(by) {
      const remap = host.state().remap;
      if (!remap) return;
      const n = remapRows(remap.q).length;
      choose({ hi: clampIndex(remap.hi + by, n) });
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
    resetAllKeys() {
      const next = withPresetKeys(overrides(), preferences().keys, null);
      if (next.length < overrides().length) host.open('replaceKeys', { replacing: { next, file: null, skipped: [] } });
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
      const replacing = { next: kept, file: baseName(path), skipped };
      // Nothing of the user's to lose: nothing to ask.
      if (overrides().length) host.open('replaceKeys', { replacing });
      else await replace(replacing);
    },
    async replaceKeys() {
      const asked = host.state().replacing;
      if (!asked) return;
      host.back();
      await replace(asked);
    },
  };
}
