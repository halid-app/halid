// App-wide commands: navigation, overlays, dialogs, undo, focus.
import type { RollId } from '../backend/contract.gen';
import { REVEAL } from '../domain/exportJobs';
import { placeScopes } from '../keys/scopes';
import { curRoll, useApp } from '../store/app';
import { useData } from '../store/data';
import { blurActive, focusById, IDS } from '../store/dom';
import { addable } from '../domain/find';
import { defineCommands } from './define';

const s = () => useApp.getState();

/** Whether the export dialog's plan has that offer, and can start. */
const offered = (kind: 'main' | 'notSkipped' | 'all') => {
  const plan = s().exportPlan;
  if (!plan || plan.blocked) return false;
  return kind === 'main' ? plan.offers.length > 0 : plan.offers.some((o) => o.offer.type === kind);
};

const showScan = async (screen: 'scan' | 'detail') => {
  if (s().screen !== 'scan' && s().screen !== 'detail') {
    const r = curRoll(s());
    if (r) await s().openScan(r.id);
    // It didn't open (offline, say): stay where we are.
    if (s().screen !== 'scan') return;
  }
  s().setScreen(screen);
};

export const appCommands = defineCommands({
  // With nowhere to go back to, the key is left alone.
  'nav.back': { title: 'Previous page', run: () => (s().goPrev() ? undefined : 'pass') },
  'nav.up': { title: 'Back one level', run: () => s().back() },
  'nav.library': { title: 'Library', run: () => s().goLibrary() },
  'scan.open': { title: 'Open scanning', run: (a: { id: RollId }) => void s().openScan(a.id) },
  'rollPage.open': { title: 'Open roll page', run: (a: { id: RollId }) => s().openRoll(a.id) },
  'review.open': { title: 'Review this roll', run: () => void showScan('scan') },
  'edit.open': { title: 'Edit the current frame', run: () => void showScan('detail') },
  'import.open': { title: 'Import a roll…', run: () => s().goImport() },
  // FR-LIB-15: every scan under a folder, with their settings; `path` searched, or one asked for.
  'import.findScans': {
    title: 'Find scans in a folder…',
    keywords: ['NAS', 'share', 'another computer', 'restore library'],
    run: (a?: { path: string }) => void s().findScans(a?.path),
  },
  'elsewhere.takeTheirs': {
    title: 'Take the other computer’s version',
    enabled: () => useData.getState().changedElsewhere.length > 0,
    run: () => void s().takeTheirs(),
  },
  'elsewhere.keepMine': {
    title: 'Keep my changes',
    enabled: () => useData.getState().changedElsewhere.length > 0,
    run: () => void s().keepMine(),
  },
  'find.add': {
    title: 'Add found scans',
    enabled: () => addable(useData.getState().find),
    run: () => void s().addFound(),
  },
  'export.open': { title: 'Export…', run: () => void s().openExport() },
  'export.frame': { title: 'Export this frame…', run: () => void s().openExport('frame') },
  'export.settings': { title: 'Export settings…', run: () => void s().openExport('roll', true) },
  'queue.toggle': { title: 'Export queue', run: () => s().toggleQueue() },
  'queue.clear': { title: 'Clear finished exports', run: () => void s().clearJobs() },
  'app.quit': { title: 'Quit', whileFailed: true, run: () => s().askQuit() },
  'app.copyDiagnostics': { title: 'Copy diagnostics', whileFailed: true, run: () => void s().copyDiagnostics() },
  // A page that couldn't be drawn: the window drawn again, from the library.
  'app.reload': {
    title: 'Reload',
    whileFailed: true,
    enabled: () => s().failure?.kind === 'crashed',
    run: () => location.reload(),
  },
  // The library's history: a deleted variant (Ctrl Z on the library's pages, §7.4).
  'library.undo': { title: 'Undo', run: () => void s().libraryUndo() },
  'library.redo': { title: 'Redo', run: () => void s().libraryRedo() },
  'palette.open': { title: 'Command palette', run: () => s().openPalette() },
  'shortcuts.toggle': {
    title: 'Keyboard shortcuts',
    keywords: ['shortcut sheet', 'keys'],
    // For where it's opened: the scopes of the keys there, Review's with a selection among them (FR-KEY-03).
    run: () => (s().overlay === 'keys' ? s().closeOverlay() : s().openSheet(placeScopes(document.activeElement, s()))),
  },
  'shortcuts.search': { title: 'Search the shortcuts', run: () => void focusById(IDS.sheetSearch) },

  // The sheet, Keys and Help's pages go back to what they were opened over.
  'dialog.close': { title: 'Close', run: () => s().closeOverlay() },
  'export.start': { title: 'Export the main choice', enabled: () => offered('main'), run: () => s().doExport('main') },
  'export.notSkipped': {
    title: 'Export every frame that isn’t skipped',
    enabled: () => offered('notSkipped'),
    run: () => s().doExport('notSkipped'),
  },
  'export.all': {
    title: 'Export all frames, skipped ones included',
    enabled: () => offered('all'),
    run: () => s().doExport('all'),
  },
  'export.fix': {
    title: 'Fix what stops the export',
    enabled: () => !!s().exportPlan?.blocked && s().exportPlan?.blocked?.type !== 'offline',
    run: () => void s().fixExport(),
  },
  'export.toggleSettings': { title: 'Show or hide the settings', run: () => s().toggleExportSettings() },
  'export.switchScope': { title: 'Whole roll ↔ this frame', run: () => s().switchExportScope() },
  'queue.next': { title: 'Next job', run: () => s().queueMove(1) },
  'queue.previous': { title: 'Previous job', run: () => s().queueMove(-1) },
  'queue.cancel': { title: 'Cancel the job — written frames stay', run: () => void s().cancelJob() },
  'queue.retry': {
    title: 'Export the frames the job didn’t write',
    enabled: () => !!useData.getState().exports[s().queueSel]?.retry,
    run: () => void s().retryJob(),
  },
  'queue.reveal': { title: REVEAL, run: () => void s().revealJob() },
  'quit.confirm': { title: 'Quit and cancel the export', run: () => void s().confirmQuit() },
  'remove.confirm': {
    title: 'Remove from library',
    run: () => {
      const roll = s().removing;
      if (roll) void s().removeRoll(roll);
    },
  },
  'variant.deleteConfirm': { title: 'Delete variant', run: () => void s().delVar() },

  // Keys the browser handles itself; bound so they are documented and hinted.
  'focus.next': { title: 'Focus next control', run: () => 'pass' },
  'focus.previous': { title: 'Focus previous control', run: () => 'pass' },
  'native.activate': { title: 'Activate the focused control', run: () => 'pass' },
  'focus.blur': { title: 'Done', run: () => blurActive() },
});
