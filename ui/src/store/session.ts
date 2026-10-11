// Starting the app: connect to a backend, take the whole state from it, and
// keep applying its batches.
import { startBackend, type Backend } from '../backend';
import type { Batch, DocRef } from '../backend/contract.gen';
import { applyBatch, emptyData, useData } from './data';
import { gpuFrame } from '../gpu/frame';
import { resetUi, useApp } from './app';

let disconnect: (() => void) | null = null;

const DOCS = {
  library: 'the library',
  customStocks: 'the custom stocks',
  setups: 'the scan setups',
  preferences: 'your preferences',
  scan: 'a scan',
  variant: 'a variant',
} as const satisfies Record<DocRef['type'], string>;

/** A save that failed is the user's to know about (FR-DATA-03). */
function warn(batch: Batch) {
  for (const e of batch.events)
    if (e.type === 'saveFailed') useApp.getState().toast(`Couldn’t save ${DOCS[e.doc.type]}: ${e.error}`);
}

/** Start (or restart) on a backend: the mock unless one is given. */
export async function startSession(make?: () => Promise<Backend>) {
  const b = await startBackend(make);
  disconnect?.();
  useData.setState(emptyData(), true);
  const stopData = b.subscribe(applyBatch);
  const stopWarnings = b.subscribe(warn);
  const stopDrops = b.platform.onDropFolder((path) => void useApp.getState().dropFolder(path));
  // Back in the window: drives may have come and gone (FR-LIB-11).
  const stopFocus = b.platform.onFocus(() => void b.call({ type: 'checkScans' }).catch(() => {}));
  // Quitting would stop an export: ask first (§10.6).
  const stopQuit = b.platform.onQuitRequested(() => useApp.getState().askQuit());
  disconnect = () => {
    stopData();
    stopWarnings();
    stopDrops();
    stopFocus();
    stopQuit();
  };
  await b.call({ type: 'snapshot' });
  // The catalog doesn't change while the app runs, so it isn't an event.
  const catalog = await b.call({ type: 'getCatalog' });
  if (catalog.type === 'catalog')
    useData.setState({
      catalog: {
        formats: catalog.formats,
        stocks: catalog.stocks,
        rawExtensions: catalog.rawExtensions,
        controls: catalog.controls,
        tokens: catalog.tokens,
      },
    });
  resetUi();
  // A lost GPU context goes back to the CPU (FR-VIEW-05).
  gpuFrame().onLost = () => void b.call({ type: 'reportGpu', report: { type: 'lost' } }).catch(() => {});
}
