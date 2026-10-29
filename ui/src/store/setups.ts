// The scan-setup library (FR-LENS-02, -03), a slice of the app store: which
// setup is selected, what it was opened to pick for (an import, or a scan's
// "Change setup…"), a new flat-field checked before it's used, and a delete
// waiting for its confirmation. The rules are the backend's.
import { backend } from '../backend';
import type { FlatWarning, Reply, Request, ScanId, SetupPatch, SetupView } from '../backend/contract.gen';
import { fileName, flatWarningText } from '../domain/setups';
import { focusById, IDS } from './dom';
import { useData } from './data';
import type { Messages } from './messages';

/** What the library was opened to pick a setup for. */
export type SetupPick = 'import' | { scan: ScanId; name: string } | null;

/** A file checked to become a setup's flat-field. */
export type FlatCandidate =
  | { setup: string; flat: string; warnings: FlatWarning[]; peak: number; camera: string | null }
  | { setup: string; flat: string; error: string };

export interface SetupLibrary {
  selected: string | null;
  pickFor: SetupPick;
  candidate: FlatCandidate | null;
  /** The setup whose delete is waiting for a second press. */
  armed: string | null;
}

/** "Change setup…" waiting for its confirmation. */
export interface PendingSetup {
  scan: ScanId;
  name: string;
  setup: string;
}

export interface SetupState {
  setupLib: SetupLibrary | null;
  pendingSetup: PendingSetup | null;
}

export interface SetupActions {
  /** Open the library: to look, or to pick a setup for an import or a scan. */
  openSetups(pickFor?: SetupPick): void;
  selectSetup(id: string): void;
  /** ↑ ↓: the setup above or below. */
  moveSetup(by: number): void;
  /** ↵: pick it, or edit its name. */
  enterSetup(): void;
  newSetup(): Promise<void>;
  updateSetup(patch: SetupPatch, messages?: Messages): Promise<Reply | null>;
  /** Replace flat…: a file picked, and checked against the setup's scans. */
  replaceFlat(): Promise<void>;
  useCandidate(): Promise<void>;
  /** Delete setup…: the first press asks, the second deletes. */
  deleteSetup(): Promise<void>;
  pickSetup(id: string): void;
  /** Change setup, confirmed: the scan is rendered again with it. */
  applySetup(): Promise<void>;
  /** Locate…: a scan's missing flat-field file, where it is now. */
  locateFlat(scan: ScanId, name: string): Promise<void>;
}

export interface SetupHost {
  state(): SetupState & { imp: { setup: string } };
  set(p: Partial<SetupState> & { overlay?: 'setups' | 'confirmSetup' | null }): void;
  send(command: Request, messages?: Messages): Promise<Reply | null>;
  toast(msg: string): void;
  impSet(p: { setup: string }): void;
  /** The folder of a scan, and what it holds: frames and variants. */
  scan(scan: ScanId): { folder: string; frames: number; variants: number } | null;
}

const setups = (): SetupView[] => useData.getState().setups;
const byId = (id: string | null) => setups().find((s) => s.id === id);

export function setupActions(host: SetupHost): SetupActions {
  const lib = () => host.state().setupLib;
  const patchLib = (p: Partial<SetupLibrary>) => {
    const l = lib();
    if (l) host.set({ setupLib: { ...l, ...p } });
  };
  const chooseFlat = () => backend().platform.chooseRaw(useData.getState().catalog.rawExtensions);

  const pickSetup = (id: string) => {
    const l = lib();
    const setup = byId(id);
    if (!l?.pickFor || !setup) return;
    if (l.pickFor === 'import') {
      host.impSet({ setup: setup.name });
      host.set({ overlay: null, setupLib: null });
      return host.toast(`Setup for this import: ${setup.name}`);
    }
    const { scan, name } = l.pickFor;
    if (setupOfScan(scan) === id) return host.toast(`${name} already uses this setup`);
    host.set({ overlay: 'confirmSetup', pendingSetup: { scan, name, setup: id } });
  };

  return {
    openSetups(pickFor = null) {
      const list = setups();
      const wanted =
        pickFor === 'import'
          ? list.find((s) => s.name === host.state().imp.setup)?.id
          : pickFor
            ? setupOfScan(pickFor.scan)
            : undefined;
      const selected = list.some((s) => s.id === wanted) ? wanted! : (list[0]?.id ?? null);
      host.set({ overlay: 'setups', setupLib: { selected, pickFor, candidate: null, armed: null } });
    },
    selectSetup(id) {
      patchLib({ selected: id, armed: null });
    },
    moveSetup(by) {
      const list = setups();
      const i = Math.max(
        0,
        list.findIndex((s) => s.id === lib()?.selected),
      );
      const next = list[Math.max(0, Math.min(list.length - 1, i + by))];
      if (next) patchLib({ selected: next.id, armed: null });
    },
    enterSetup() {
      const l = lib();
      if (l?.pickFor && l.selected) pickSetup(l.selected);
      else focusById(IDS.setupName);
    },
    async newSetup() {
      const r = await host.send({ type: 'createSetup', name: 'New setup' });
      if (r?.type !== 'setup') return;
      patchLib({ selected: r.setup.id, armed: null });
      // The name, ready to be typed over.
      setTimeout(() => {
        const el = document.getElementById(IDS.setupName);
        if (el instanceof HTMLInputElement) {
          el.focus();
          el.select();
        }
      }, 0);
    },
    async updateSetup(patch, messages) {
      const id = lib()?.selected;
      return id ? host.send({ type: 'updateSetup', setup: id, patch }, messages) : null;
    },
    async replaceFlat() {
      const setup = byId(lib()?.selected ?? null);
      if (!setup) return;
      const flat = await chooseFlat();
      if (!flat) return;
      try {
        const r = await backend().call({ type: 'checkFlat', flat, folder: setup.folder });
        if (r.type === 'flatChecked') patchLib({ candidate: { setup: setup.id, flat, ...r } });
      } catch {
        patchLib({ candidate: { setup: setup.id, flat, error: `Can’t read ${fileName(flat)} as a RAW file` } });
      }
    },
    async useCandidate() {
      const c = lib()?.candidate;
      const setup = byId(c?.setup ?? null);
      if (!c || !setup || 'error' in c) return;
      if (await host.send({ type: 'setSetupFlat', setup: setup.id, flat: c.flat })) {
        patchLib({ candidate: null });
        host.toast(`New flat-field for “${setup.name}” — existing scans keep the flat they were made with`);
      }
    },
    async deleteSetup() {
      const l = lib();
      const setup = byId(l?.selected ?? null);
      if (!l || !setup) return;
      if (l.armed !== setup.id) return patchLib({ armed: setup.id });
      if (!(await host.send({ type: 'deleteSetup', setup: setup.id }))) return;
      patchLib({ selected: setups()[0]?.id ?? null, armed: null, candidate: null });
      host.toast(`Deleted “${setup.name}” — scans made with it keep their own copy`);
    },
    pickSetup,
    async applySetup() {
      const p = host.state().pendingSetup;
      const setup = byId(p?.setup ?? null);
      if (!p || !setup) return;
      host.set({ overlay: null, pendingSetup: null, setupLib: null });
      if (!(await host.send({ type: 'setScanSetup', scan: p.scan, setup: setup.id }))) return;
      const held = host.scan(p.scan);
      const n = held?.variants ?? 1;
      host.toast(
        `${p.name} now uses “${setup.name}” — rendering ${held?.frames ?? 0} frames × ${n} variant${n === 1 ? '' : 's'}`,
      );
    },
    async locateFlat(scan, name) {
      const held = host.scan(scan);
      const flat = await chooseFlat();
      if (!flat || !held) return;
      let problems: string[] = [];
      try {
        const r = await backend().call({ type: 'checkFlat', flat, folder: held.folder });
        if (r.type === 'flatChecked') problems = r.warnings.map(flatWarningText);
      } catch {
        return host.toast(`Can’t read ${fileName(flat)} as a RAW file`);
      }
      if (!(await host.send({ type: 'relinkFlat', scan, flat }))) return;
      host.toast(`Found ${fileName(flat)} — ${name} relinked${problems.length ? `. ${problems[0]}` : ''}`);
    },
  };
}

/** The setup a scan was made with, as the library knows it. */
function setupOfScan(scan: ScanId): string | undefined {
  for (const roll of Object.values(useData.getState().rolls))
    for (const e of roll.scans) if (e.id === scan) return e.summary?.setup?.id ?? e.summary?.scanSetupId ?? undefined;
  return undefined;
}
