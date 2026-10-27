// The native menu's shortcuts (app/menu.json, macOS), in the key map's
// notation: a remapping can't take them (FR-KEY-06). menu.test.ts checks
// they agree with the menu.
import type { CommandId } from '../commands';

export const MENU_KEYS: Readonly<Record<string, string>> = {
  hide: 'Ctrl+H',
  hideOthers: 'Alt+Ctrl+H',
  quit: 'Ctrl+Q',
  cut: 'Ctrl+X',
  copy: 'Ctrl+C',
  paste: 'Ctrl+V',
  selectAll: 'Ctrl+A',
  minimize: 'Ctrl+M',
  closeWindow: 'Ctrl+W',
};

/**
 * Menu items the key map runs too, for Windows and Linux, which have no
 * menu bar: the same key means the same there (the menu's Quit is the
 * app's own, which asks first while exporting).
 */
export const MENU_COMMANDS: Readonly<Record<string, CommandId>> = { quit: 'app.quit' };

/**
 * What the menu items of the UI's own run (the Help menu, FR-HELP-03, and the
 * application menu's Check for Updates…, NFR-DIST-02): the app sends their names.
 */
export const MENU_RUNS: Readonly<Record<string, CommandId>> = {
  checkUpdates: 'updates.check',
  help: 'help.open',
  guide: 'guide.open',
  shortcuts: 'shortcuts.toggle',
  welcome: 'welcome.open',
  whatsNew: 'whatsNew.open',
  report: 'help.report',
};
