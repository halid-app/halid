// The library (§6.11), a slice of the app store: its view (strips or
// sleeves), the selection and the sleeve open, and the query as typed —
// sort, search and filters — whose result is the backend's
// (`useData().view`). The roll page's undo of a deleted variant is here too.
import type {
  Filters,
  LibraryQuery,
  Pick as VariantRef,
  Reply,
  Request,
  RollEntry,
  RollId,
  Sort,
} from '../backend/contract.gen';
import { DEFAULT_QUERY, NO_FILTERS } from '../domain/library';
import type { LibView, Screen } from '../domain/types';
import { useData } from './data';
import type { Messages } from './messages';

export interface LibraryState {
  libView: LibView;
  libSel: number;
  /** The library list's inner width: how many sleeve pages fit across. */
  libWidth: number;
  sleeveOpen: RollId | null;
  /** The library query as typed; the backend's result is `useData().view`. */
  query: LibraryQuery;
}

export const initialLibrary = (): LibraryState => ({
  libView: 'strips',
  libSel: 0,
  libWidth: typeof window === 'undefined' ? 1440 : window.innerWidth,
  sleeveOpen: null,
  query: DEFAULT_QUERY,
});

/** The rolls the library shows, in order: the backend's answer to the query. */
export const libList = (): RollEntry[] => {
  const d = useData.getState();
  return (d.view?.rolls ?? []).flatMap((id) => (d.rolls[id] ? [d.rolls[id]] : []));
};

export interface LibraryActions {
  setLibView(v: LibView): void;
  setLibSel(i: number): void;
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

/** What the library needs from the app store it lives in. */
export interface LibraryHost {
  state(): LibraryState & { screen: Screen };
  set(p: Partial<LibraryState> & { rowSel?: VariantRef }): void;
  send(command: Request, messages?: Messages): Promise<Reply | null>;
  toast(msg: string): void;
}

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
    setLibSel(libSel) {
      host.set({ libSel });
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
