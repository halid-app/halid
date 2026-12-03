// The library (§6.11): the query as typed is the UI's, its result the backend's (`useData().view`).
import type { Filters, LibraryQuery, Pick as VariantRef, RollId, Sort } from '../backend/contract.gen';
import { DEFAULT_QUERY, NO_FILTERS } from '../domain/library';
import type { LibView, Screen } from '../domain/types';
import type { SliceHost } from './slice';

export interface LibraryState {
  libView: LibView;
  /** The filter row asked for (`f`); it shows anyway while a filter is on. */
  libFilters: boolean;
  libSel: number;
  /** The frame `h` `l` marked on a roll's strip, which `o` opens; opening a scan uses it up (#591). */
  libFrame: { roll: RollId; index: number } | null;
  /** Counts the jumps to a roll (a month's first): each puts it at the top of the view. */
  libJumps: number;
  /** The library list's inner width: how many sleeve pages fit across. */
  libWidth: number;
  sleeveOpen: RollId | null;
  query: LibraryQuery;
}

export const initialLibrary = (): LibraryState => ({
  libView: 'strips',
  libFilters: false,
  libSel: 0,
  libFrame: null,
  libJumps: 0,
  libWidth: typeof window === 'undefined' ? 1440 : window.innerWidth,
  sleeveOpen: null,
  query: DEFAULT_QUERY,
});

export interface LibraryActions {
  setLibView(v: LibView): void;
  toggleLibFilters(): void;
  /** With `jump`, the roll goes to the top of the view, not just into it. */
  setLibSel(i: number, jump?: boolean): void;
  markLibFrame(roll: RollId, index: number): void;
  setLibWidth(width: number): void;
  setSort(s: Sort): void;
  setSearch(q: string): void;
  setFilter(patch: Partial<Filters>): void;
  clearFilters(): void;
  openSleeve(id: RollId, i?: number): void;
  closeSleeve(): void;
  libraryUndo(): Promise<void>;
  libraryRedo(): Promise<void>;
}

export type LibraryHost = SliceHost<LibraryState & { screen: Screen }, Partial<LibraryState> & { rowSel?: VariantRef }>;

export function libraryActions(host: LibraryHost): LibraryActions {
  const query = (q: Partial<LibraryQuery>) => {
    const next = { ...host.state().query, ...q };
    host.set({ query: next });
    void host.send({ type: 'setLibraryQuery', query: next });
  };

  return {
    setLibView(libView) {
      host.set({ libView });
    },
    toggleLibFilters() {
      host.set({ libFilters: !host.state().libFilters });
    },
    setLibSel(libSel, jump = false) {
      host.set(jump ? { libSel, libJumps: host.state().libJumps + 1 } : { libSel });
    },
    markLibFrame(roll, index) {
      host.set({ libFrame: { roll, index } });
    },
    setLibWidth(libWidth) {
      if (libWidth !== host.state().libWidth) host.set({ libWidth });
    },
    setSort(sort) {
      query({ sort });
    },
    setSearch(search) {
      host.set({ libSel: 0 });
      query({ search });
    },
    setFilter(patch) {
      host.set({ libSel: 0 });
      query({ filters: { ...host.state().query.filters, ...patch } });
    },
    clearFilters() {
      query({ filters: NO_FILTERS, search: '' });
    },
    openSleeve(id, i) {
      host.set({ sleeveOpen: id, libSel: i ?? host.state().libSel });
    },
    closeSleeve() {
      host.set({ sleeveOpen: null });
    },
    async libraryUndo() {
      const reply = await host.send({ type: 'libraryUndo' });
      if (reply?.type !== 'variantRestored') return;
      if (host.state().screen === 'roll') host.set({ rowSel: { scan: reply.scan, variant: reply.variant } });
      host.toast('Undo');
    },
    async libraryRedo() {
      if ((await host.send({ type: 'libraryRedo' }))?.type === 'variantDeleted') host.toast('Redo');
    },
  };
}
