// Starting the app: take the whole state from a backend, then keep applying its batches.
import { startBackend, type Backend } from '../backend';
import type { Batch, DocRef, Suggestion } from '../backend/contract.gen';
import { applyBatch, emptyData, useData } from './data';
import { gpuFrame } from '../gpu/frame';
import { resetUi, useApp } from './app';
import { watchForUpdates } from './updates';
import { watchDisplay } from './display';
import { runCommand } from '../commands';
import { keyLabel } from '../keys/describe';
import { MENU_RUNS } from '../keys/menuKeys';
import { saveProblemText } from '../domain/problems';
import { baseName } from '../lib/paths';
import { reloadedText, scanOf } from '../domain/elsewhere';
import { askAgain } from './elsewhere';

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

/** What the core offers, as the user reads it. */
const SUGGESTIONS = {
  // FR-GEO-03: a second frame flipped by hand.
  flipScan: () =>
    `Two frames flipped. Is the whole roll mirrored? ${keyLabel('edit.flipScan')} flips every frame of the scan.`,
} satisfies Record<Suggestion['type'], () => string>;

/** Failed saves (FR-DATA-03), variants that couldn't be deleted, restores (NFR-REL-02) and the core's offers. */
function tell(batch: Batch) {
  for (const e of batch.events) {
    if (e.type === 'saveFailed')
      useApp.getState().say(`Couldn’t save ${DOCS[e.doc.type]}: ${saveProblemText(e.problem)}`);
    if (e.type === 'variantNotDeleted')
      useApp.getState().say(`Couldn’t delete the variant: ${saveProblemText(e.problem)}`);
    if (e.type === 'restored') useApp.getState().say(restoredText(e.files));
    if (e.type === 'scanReloaded') useApp.getState().say(reloadedText(scanOf(useData.getState().rolls, e.scan)));
    if (e.type === 'suggested') useApp.getState().say(SUGGESTIONS[e.suggestion.type]());
    if (e.type === 'taught') useApp.getState().say(taughtText(e.frame, e.frames));
  }
}

/** What a frame teaching its run tells the user, once the analysis is in (FR-GEO-11). */
const taughtText = (frame: number, frames: number) =>
  frames
    ? `${frames} frame${frames === 1 ? '' : 's'} to check placed again by frame ${frame}’s corners`
    : `Frame ${frame}’s corners placed no frame to check again`;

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
  const stopWarnings = b.subscribe(tell);
  const stopDrops = b.platform.onDropFolder((path) => void useApp.getState().dropFolder(path));
  // Back in the window: drives may have come and gone (FR-LIB-11).
  // And another computer may have saved the open scan (FR-DATA-09).
  const stopFocus = b.platform.onFocus(() => {
    askAgain(useApp);
    void b.call({ type: 'checkScans' }).catch(() => {});
  });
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
  // The welcome on a first start (FR-HELP-01); what's new after an update (NFR-DIST-02).
  const version = await b.platform.appInfo().then(
    (info) => info.version,
    () => '',
  );
  if (!useApp.getState().welcomeIfFirst(version) && version) useApp.getState().whatsNewIfUpdated(version);
  // A newer release, when Check for updates is on (NFR-DIST-02).
  watchForUpdates(() => useApp.getState().lookForUpdates());
  // A lost GPU context goes back to the CPU (FR-VIEW-05).
  gpuFrame().onLost = () => void b.call({ type: 'reportGpu', report: { type: 'lost' } }).catch(() => {});
}
