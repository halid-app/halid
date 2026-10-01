// App-wide commands: navigation, overlays, dialogs, undo, focus.
import { useApp } from '../store/app';
import { blurActive } from '../store/dom';
import { defineCommands } from './define';

const s = () => useApp.getState();

export const appCommands = defineCommands({
  // Esc outside any overlay: back to the page you came from. With nowhere
  // to go back to, the key is left alone.
  'nav.back': { title: 'Previous page', run: () => (s().goPrev() ? undefined : 'pass') },
  'nav.up': { title: 'Back one level', run: () => s().back() },
  'nav.library': { title: 'Library', run: () => s().goLibrary() },
  'scan.open': { title: 'Open scanning', run: (a: { id: string }) => s().openScan(a.id) },
  'rollPage.open': { title: 'Open roll page', run: (a: { id: string }) => s().openRoll(a.id) },
  'review.open': { title: 'Review this roll', run: () => s().openScan(s().rollId) },
  'edit.open': {
    title: 'Edit the current frame',
    run: () => {
      if (s().screen !== 'scan' && s().screen !== 'detail') s().openScan(s().rollId);
      s().setScreen('detail');
    },
  },
  'import.open': { title: 'Import a roll…', run: () => s().goImport() },
  'export.open': { title: 'Export…', run: () => s().openExport() },
  'edit.undo': { title: 'Undo', run: () => s().undo() },
  'palette.open': { title: 'Command palette', run: () => s().openPalette() },
  'shortcuts.toggle': {
    title: 'Keyboard shortcuts',
    run: () => s().setOverlay(s().overlay === 'keys' ? null : 'keys'),
  },

  'dialog.close': { title: 'Close', run: () => s().setOverlay(null) },
  'export.accepted': { title: 'Export accepted frames', run: () => s().doExport(false) },
  'export.all': { title: 'Export all frames', run: () => s().doExport(true) },
  'remove.confirm': { title: 'Remove from library', run: () => s().removeCur() },
  'variant.deleteConfirm': { title: 'Delete variant', run: () => s().delVar() },

  // Keys the browser handles itself; bound so they are documented and hinted.
  'focus.next': { title: 'Focus next control', run: () => 'pass' },
  'focus.previous': { title: 'Focus previous control', run: () => 'pass' },
  'native.activate': { title: 'Activate the focused control', run: () => 'pass' },
  'focus.blur': { title: 'Done', run: () => blurActive() },
});
