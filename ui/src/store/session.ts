// Starting the app: connect to a backend, take the whole state from it, and
// keep applying its batches.
import { startBackend, type Backend } from '../backend';
import type { Batch, DocRef } from '../backend/contract.gen';
import { applyBatch, emptyData, useData } from './data';
import { gpuFrame } from '../gpu/frame';
import { resetUi, useApp } from './app';
import { watchDisplay } from './display';
import { runCommand } from '../commands';
import { MENU_RUNS } from '../keys/menuKeys';
import { saveProblemText } from '../domain/problems';
import { baseName } from '../lib/paths';

let disconnect: (() => void) | null = null;

const DOCS = {
  library: 'the library',
  customStocks: 'the custom stocks',
  setups: 'the scan setups',
  recipes: 'the recipes',
  exportPresets: 'the export presets',
  preferences: 'your preferences',
  keyMap: 'your key map',
  scan: 'a scan',
  variant: 'a variant',
} as const satisfies Record<DocRef['type'], string>;

/**
 * A save that failed is the user's to know about (FR-DATA-03), and so is a
 * damaged file that came back from its last good copy (NFR-REL-02).
 */
function warn(batch: Batch) {
  for (const e of batch.events) {
    if (e.type === 'saveFailed')
      useApp.getState().toast(`Couldn’t save ${DOCS[e.doc.type]}: ${saveProblemText(e.problem)}`);
    if (e.type === 'restored') useApp.getState().toast(restoredText(e.files));
  }
}

/** What a restore tells the user. */
export function restoredText(files: string[]): string {
  const names = files.map(baseName).join(', ');
  return `${names} ${files.length === 1 ? 'was' : 'were'} damaged and came back from the last good copy — the latest change may be missing`;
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
  // The theme and the UI's scale, from the preferences (NFR-ACC-01).
  const stopDisplay = watchDisplay(b.platform);
  // macOS's Help menu (FR-HELP-03).
  const stopMenu = b.platform.onMenu((item) => {
    const command = MENU_RUNS[item];
    if (command) runCommand(command);
  });
  disconnect = () => {
    stopData();
    stopWarnings();
    stopDrops();
    stopFocus();
    stopQuit();
    stopDisplay();
    stopMenu();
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
  // A first start: the welcome, once (FR-HELP-01). After an update: what's
  // new in it, once (NFR-DIST-02).
  const version = await b.platform.appInfo().then(
    (info) => info.version,
    () => '',
  );
  if (!useApp.getState().welcomeIfFirst(version) && version) useApp.getState().whatsNewIfUpdated(version);
  // A newer release, when Check for updates is on (NFR-DIST-02).
  void useApp
    .getState()
    .checkUpdatesAtStart()
    .catch(() => {});
  // A lost GPU context goes back to the CPU (FR-VIEW-05).
  gpuFrame().onLost = () => void b.call({ type: 'reportGpu', report: { type: 'lost' } }).catch(() => {});
}
