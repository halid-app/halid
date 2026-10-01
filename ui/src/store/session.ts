// Starting the app: connect to a backend, take the whole state from it, and
// keep applying its batches.
import { startBackend, type Backend } from '../backend';
import { applyBatch, emptyData, useData } from './data';
import { resetUi } from './app';

let disconnect: (() => void) | null = null;

/** Start (or restart) on a backend: the mock unless one is given. */
export async function startSession(make?: () => Promise<Backend>) {
  const b = await startBackend(make);
  disconnect?.();
  useData.setState(emptyData(), true);
  disconnect = b.subscribe(applyBatch);
  await b.call({ type: 'snapshot' });
  // The catalog doesn't change while the app runs, so it isn't an event.
  const catalog = await b.call({ type: 'getCatalog' });
  if (catalog.type === 'catalog') useData.setState({ catalog: { formats: catalog.formats, stocks: catalog.stocks } });
  resetUi();
}
