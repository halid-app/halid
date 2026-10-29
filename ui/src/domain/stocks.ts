// Film stocks as the UI shows them (FR-LIB-03). The catalog itself is the
// backend's (crates/halid-core/data/stocks.json).
import type { CatalogStock, Process, Stock } from '../backend/contract.gen';
import { useData } from '../store/data';

export const PROCESS_LABELS = {
  c41: 'C-41',
  bw: 'B&W',
  e6: 'E-6',
  ecn2: 'ECN-2',
} as const satisfies Record<Process, string>;

/** What picking a stock of this process tells the user. */
export const PROCESS_NOTICES: Partial<Record<Process, string>> = {
  e6: 'E-6 slide film is not supported yet — conversion will treat it as C-41',
  ecn2: 'ECN-2 motion-picture film is converted as C-41',
};

/** "Kodak Portra 400 · C-41 · ISO 400". */
export const stockText = (s: Stock) =>
  [s.name, PROCESS_LABELS[s.process], s.iso ? `ISO ${s.iso}` : null].filter(Boolean).join(' · ');

/** Every whitespace-separated token must appear in "name process iso N". */
export function searchStocks<S extends Stock>(query: string, stocks: readonly S[]): S[] {
  const toks = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  return stocks.filter((st) => {
    const hay = `${st.name} ${PROCESS_LABELS[st.process]} iso ${st.iso ?? ''}`.toLowerCase();
    return toks.every((t) => hay.includes(t));
  });
}

/** A stock's name by its ID: the catalog's, or a custom stock's; the ID when it's neither. */
export function stockName(
  id: string,
  d: { catalog: { stocks: readonly CatalogStock[] }; customStocks: readonly Stock[] },
): string {
  return d.catalog.stocks.find((s) => s.id === id)?.name ?? d.customStocks.find((s) => s.id === id)?.name ?? id;
}

/** The copy of a catalog entry a roll keeps. */
export const catalogStock = (c: CatalogStock): Stock => ({ id: c.id, name: c.name, process: c.process, iso: c.iso });

/** The stock picker's list: the catalog in its order, then the saved custom stocks. */
export function pickerStocks(query: string): Stock[] {
  const { catalog, customStocks } = useData.getState();
  const all = [
    ...catalog.stocks.map(catalogStock),
    ...customStocks.filter((c) => !catalog.stocks.some((x) => x.id === c.id)),
  ];
  return searchStocks(query, all);
}
