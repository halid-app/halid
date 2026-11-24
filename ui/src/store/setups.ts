// The scan-setup library (FR-LENS-02, -03), a slice of the app store: which
// setup is selected, what it was opened to pick for (an import, or a scan's
// "Change setup…"), a new flat-field checked before it's used, a delete
// waiting for its confirmation, and an opened scan's question about its
// setup, edited since. The rules are the backend's.
import { backend } from '../backend';
import type {
  FlatWarning,
  ImportPatch,
  NewerSetup,
  Reply,
  ScanId,
  SetupPatch,
  SetupView,
} from '../backend/contract.gen';
import { findScan } from '../domain/rolls';
import { fileName, flatWarningText } from '../domain/setups';
import { clampIndex } from '../lib/lists';
import { focusById, IDS, selectField } from './dom';
import { useData } from './data';
import type { Messages } from './messages';
import type { OverlayHost } from './overlays';
import type { SliceHost } from './slice';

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
  /** The setup the scan has, edited since: taken as it is now. */
  again: boolean;
}

/** A scan opened whose setup was edited since it was made: use the setup as it is now, or keep the scan's. */
export interface OfferedSetup extends NewerSetup {
  scan: ScanId;
}

export interface SetupState {
  setupLib: SetupLibrary | null;
  pendingSetup: PendingSetup | null;
  newerSetup: OfferedSetup | null;
}

export const initialSetups = (): SetupState => ({ setupLib: null, pendingSetup: null, newerSetup: null });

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
  pickSetup(id: string): Promise<void>;
  /** Change setup, confirmed: the scan is rendered again with it. */
  applySetup(): Promise<void>;
  /** Locate…: a scan's missing flat-field file, where it is now. */
  locateFlat(scan: ScanId, name: string): Promise<void>;
  /** A scan opened whose setup was edited since: ask (FR-LENS-02). */
  offerNewerSetup(scan: ScanId, newer: NewerSetup): void;
  /** ↵: the scan takes its setup as it is now, and renders again. */
  takeNewerSetup(): Promise<void>;
  /** K: the scan keeps its own copy, until the setup's next edit. */
  keepScanSetup(): Promise<void>;
}

export interface SetupHost
  extends
    SliceHost<SetupState, Partial<SetupState>>,
    OverlayHost<'setups' | 'confirmSetup' | 'newerSetup', Partial<SetupState>> {
  /** The import's scan setup changed (FR-IMP-06). */
  changeImport(patch: ImportPatch): Promise<void>;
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

  const pickSetup = async (id: string) => {
    const l = lib();
    const setup = byId(id);
    if (!l?.pickFor || !setup) return;
    if (l.pickFor === 'import') {
      void host.changeImport({ setup: setup.name });
      host.close();
      return host.toast(`Setup for this import: ${setup.name}`);
    }
    const { scan, name } = l.pickFor;
    // Its own setup again takes the library's edits since, as a recipe does (FR-ADJ-06): when they render it differently.
    const again = setupOfScan(scan) === id;
    if (again) {
      const reply = await host.send({ type: 'setScanSetup', scan, setup: id, apply: false });
      if (reply?.type !== 'setupChanges') return;
      if (!reply.changes.length) return host.toast(`${name} already uses this setup`);
    }
    host.open('confirmSetup', { pendingSetup: { scan, name, setup: id, again } });
  };

  return {
    openSetups(pickFor = null) {
      const list = setups();
      const wanted =
        pickFor === 'import'
          ? list.find((s) => s.name === useData.getState().importView?.setup)?.id
          : pickFor
            ? setupOfScan(pickFor.scan)
            : undefined;
      const selected = list.some((s) => s.id === wanted) ? wanted! : (list[0]?.id ?? null);
      host.open('setups', { setupLib: { selected, pickFor, candidate: null, armed: null } });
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
      const next = list[clampIndex(i + by, list.length)];
      if (next) patchLib({ selected: next.id, armed: null });
    },
    enterSetup() {
      const l = lib();
      if (l?.pickFor && l.selected) void pickSetup(l.selected);
      else focusById(IDS.setupName);
    },
    async newSetup() {
      const r = await host.send({ type: 'createSetup', name: 'New setup' });
      if (r?.type !== 'setup') return;
      patchLib({ selected: r.setup.id, armed: null });
      selectField(IDS.setupName);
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
        host.toast(
          `New flat-field for “${setup.name}” — scans made with it ask whether to use it when they’re next opened`,
        );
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
      host.close();
      if (!(await host.send({ type: 'setScanSetup', scan: p.scan, setup: setup.id, apply: true }))) return;
      const held = host.scan(p.scan);
      const n = held?.variants ?? 1;
      host.toast(
        `${p.name} now uses “${setup.name}”${p.again ? ' as it is' : ''} — rendering ${held?.frames ?? 0} frames × ${n} variant${n === 1 ? '' : 's'}`,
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
    offerNewerSetup(scan, newer) {
      host.open('newerSetup', { newerSetup: { scan, ...newer } });
    },
    async takeNewerSetup() {
      const offer = host.state().newerSetup;
      if (!offer) return;
      host.close();
      if (!(await host.send({ type: 'setScanSetup', scan: offer.scan, setup: offer.setup, apply: true }))) return;
      const held = host.scan(offer.scan);
      const n = held?.variants ?? 1;
      host.toast(
        `This scan now uses “${offer.name}” as it is — rendering ${held?.frames ?? 0} frames × ${n} variant${n === 1 ? '' : 's'}`,
      );
    },
    async keepScanSetup() {
      const offer = host.state().newerSetup;
      if (!offer) return;
      host.close();
      if (!(await host.send({ type: 'keepScanSetup', scan: offer.scan }))) return;
      host.toast(`This scan keeps the setup it was made with — it asks again if “${offer.name}” is edited again`);
    },
  };
}

/** The setup a scan was made with, as the library knows it. */
function setupOfScan(scan: ScanId): string | undefined {
  const summary = findScan(useData.getState().rolls, scan)?.entry.summary;
  return summary?.setup?.id ?? summary?.scanSetupId ?? undefined;
}
