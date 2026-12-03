// Navigation: Esc goes back to the page you came from (§7.4); `Ctrl [` steps up a level (Edit → Review → roll page → library).
import type { NewerSetup, Pick as VariantRef, RollId, ScanId } from '../backend/contract.gen';
import { sameVariant, scansOf, variantOf } from '../domain/rolls';
import type { Screen } from '../domain/types';
import { clampIndex } from '../lib/lists';
import type { useApp } from './app';
import { rollOnShow, useData } from './data';
import { keyLabel } from '../keys/describe';
import { importKept, initialImport, type ImportState } from './import';
import type { LibraryState } from './library';
import { OFFLINE } from './messages';
import type { OverlayHost } from './overlays';
import type { RollState } from './roll';
import type { SelectionState } from './selection';
import type { SliceHost } from './slice';

export interface NavState {
  screen: Screen;
  /** Where Import was opened from, for its back button. */
  from: Screen;
  /** The roll on the roll page, or open in Review and Edit. */
  rollId: RollId | null;
  /** The variant Review and Edit show. */
  view: VariantRef | null;
}

export const initialNav = (): NavState => ({ screen: 'library', from: 'library', rollId: null, view: null });

export interface NavActions {
  openScan(id: RollId, frame?: number): Promise<void>;
  openVariant(id: RollId, ref: VariantRef, frame?: number): Promise<void>;
  openRoll(id: RollId): void;
  /** `Ctrl [`: up a level. */
  back(): void;
  /** Esc: back to the page you came from. False when there's none to go back to. */
  goPrev(): boolean;
  goLibrary(): void;
  /** The import left before it was done, when it's the one asked for (a new roll's, or of `target`); else a new one. */
  goImport(mode?: ImportState['mode'], target?: RollId): void;
  /** A new import, the one under way let go: of a new roll, or of a new scan of `target`. */
  newImport(mode?: ImportState['mode'], target?: RollId): void;
  setScreen(screen: 'scan' | 'detail'): void;
  toggleEdit(): void;
}

/** What a page change sets beside the page: the cursor, and what the pages had open. */
type Opened = Partial<
  NavState &
    SelectionState &
    Pick<LibraryState, 'sleeveOpen' | 'libFrame'> &
    Pick<RollState, 'rowSel' | 'shotMode'> & { active: number; before: boolean; imp: ImportState }
>;

export interface NavHost
  extends
    SliceHost<
      NavState &
        Pick<LibraryState, 'libSel' | 'sleeveOpen'> & { active: number; imp: ImportState; toastMsg: string | null },
      Opened
    >,
    OverlayHost<never, Opened> {
  reportCursor(): void;
  /** The scan opened, and its setup was edited since: ask about it (FR-LENS-02). */
  offerNewerSetup(scan: ScanId, newer: NewerSetup): void;
}

/** Pages visited, for Esc ("back to the page you came from"). */
const history: Pick<NavState, 'screen' | 'rollId' | 'view'>[] = [];
/** Going back: the page change it makes isn't recorded. */
let popping = false;

export function resetNav() {
  history.length = 0;
  popping = false;
}

/** The import is a way into a roll, not a page to go back to: leaving it, Esc goes back to where it started (§7.4). */
export function watchNav(app: typeof useApp) {
  app.subscribe((s, prev) => {
    if (s.screen === prev.screen && s.rollId === prev.rollId) return;
    if (!popping && prev.screen !== 'import') {
      history.push({ screen: prev.screen, rollId: prev.rollId, view: prev.view });
      if (history.length > 50) history.shift();
    }
    popping = false;
  });
}

const data = () => useData.getState();

/** The variant open in the backend. */
const openRef = (): VariantRef | null => {
  const o = data().open;
  return o && { scan: o.scan.id, variant: o.variant.meta.id };
};

export function navActions(host: NavHost): NavActions {
  const openRoll = (id: RollId) => {
    const r = data().rolls[id];
    if (!r) return;
    const scans = scansOf(r, data().setups, data().flats);
    const { scan, variant } = variantOf(scans, r.pick);
    host.close({
      screen: 'roll',
      rollId: id,
      rowSel: scan && variant ? { scan: scan.id, variant: variant.id } : null,
      shotMode: null,
      sleeveOpen: null,
    });
  };

  const openVariant = async (id: RollId, ref: VariantRef, frame?: number) => {
    // Frames are matched across a roll's scans and variants by number (FR-VER-04), so switching keeps the frame.
    const was = openRef();
    const switching = !!was && !sameVariant(was, ref) && !!data().rolls[id]?.scans.some((e) => e.id === was.scan);
    // Another variant of the scan on show isn't coming to the scan.
    const screen = host.state().screen;
    const staying = (screen === 'scan' || screen === 'detail') && was?.scan === ref.scan;
    frame ??= switching ? host.state().active : undefined;
    const reply = await host.send(
      { type: 'openScan', scan: ref.scan, variant: ref.variant },
      { offline: OFFLINE.review, notLoaded: OFFLINE.review },
    );
    // A scan whose settings are damaged shows its roll page instead, where it can start over: why is said there.
    if (!reply && data().unreadable[ref.scan]?.type === 'damaged' && host.state().screen !== 'roll') {
      const why = host.state().toastMsg;
      openRoll(id);
      if (why) host.toast(why);
    }
    const open = data().open;
    if (!reply || !open) return;
    const n = open.frameIds.length;
    host.close({
      screen: 'scan',
      rollId: id,
      view: { scan: ref.scan, variant: ref.variant },
      active: clampIndex(frame ?? open.variant.strip.activeFrame - 1, n),
      selection: null,
      sleeveOpen: null,
      libFrame: null,
      before: false,
    });
    if (frame !== undefined) host.reportCursor();
    // Asked once the scan shows: opening it closed what was open before.
    if (!staying && reply.type === 'opened' && reply.newerSetup) host.offerNewerSetup(ref.scan, reply.newerSetup);
  };

  /** Said as the import is left, so a habitual Esc loses nothing: once the page has changed, as a message is the page's it's said on. */
  const leaving = () => {
    const kept = host.state().screen === 'import' && importKept(host.state().imp, data());
    return () => {
      if (kept) host.toast(`Import kept: ${keyLabel('import.open')} goes back to it`);
    };
  };

  const back = () => {
    const said = leaving();
    const s = host.state();
    if (s.screen === 'detail') host.set({ screen: 'scan' });
    else if (s.screen === 'scan') {
      if (s.rollId) openRoll(s.rollId);
    } else if (s.screen === 'import') {
      host.set({ screen: s.from === 'roll' ? 'roll' : 'library' });
    } else host.close({ screen: 'library' });
    said();
  };

  const newImport = (mode?: ImportState['mode'], target?: RollId) => {
    const s = host.state();
    // A new import starts with no folder: one being read stops.
    void host.send({ type: 'closeFolder' });
    host.close({
      screen: 'import',
      from: s.screen === 'import' ? s.from : s.screen,
      sleeveOpen: null,
      imp: initialImport(mode, target ?? rollOnShow(data(), s)?.id),
    });
  };

  return {
    async openScan(id, frame) {
      const r = data().rolls[id];
      if (!r) return;
      const { scan, variant } = variantOf(scansOf(r, data().setups, data().flats), r.pick);
      if (scan && variant) await openVariant(id, { scan: scan.id, variant: variant.id }, frame);
    },
    openVariant,
    openRoll,
    back,
    goPrev() {
      // Not to the page on show: an import started from a roll page returns to it.
      const s = host.state();
      const here = (p: (typeof history)[number]) =>
        p.screen === s.screen && p.rollId === s.rollId && (p.view === s.view || sameVariant(p.view, s.view));
      let prev = history.pop();
      while (prev && here(prev)) prev = history.pop();
      if (!prev) {
        if (host.state().screen !== 'library') {
          back();
          return true;
        }
        return false;
      }
      const said = leaving();
      const scanPage = prev.screen === 'scan' || prev.screen === 'detail';
      if (scanPage && prev.view && prev.rollId && !sameVariant(prev.view, openRef())) {
        // Back to a variant that's no longer open: open it again.
        void openVariant(prev.rollId, prev.view).then(() => {
          host.set({ screen: prev.screen });
          said();
        });
        return true;
      }
      popping = true;
      host.close({ screen: prev.screen, rollId: prev.rollId, view: prev.view, sleeveOpen: null });
      said();
      return true;
    },
    goLibrary() {
      host.close({ screen: 'library', sleeveOpen: null });
    },
    goImport(mode, target) {
      const s = host.state();
      const asked = !mode || (s.imp.mode === mode && s.imp.target === target);
      // On the import page, `Ctrl+I` starts over.
      if (s.screen === 'import' || !asked || !importKept(s.imp, data())) return newImport(mode, target);
      host.close({ screen: 'import', from: s.screen, sleeveOpen: null });
    },
    newImport,
    setScreen(screen) {
      host.set({ screen });
    },
    toggleEdit() {
      host.set({ screen: host.state().screen === 'detail' ? 'scan' : 'detail' });
    },
  };
}
