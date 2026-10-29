// The native menu's shortcuts (app/menu.json, macOS), in the key map's
// notation: a remapping can't take them (FR-KEY-06). menu.test.ts checks
// they agree with the menu.
import type { CommandId } from '../commands';

/** The menu's items with a shortcut: its keys, and the item as macOS names it. */
export const MENU_ITEMS: Readonly<Record<string, { keys: string; title: string }>> = {
  hide: { keys: 'Ctrl+H', title: 'Hide Halid' },
  hideOthers: { keys: 'Alt+Ctrl+H', title: 'Hide Others' },
  quit: { keys: 'Ctrl+Q', title: 'Quit' },
  cut: { keys: 'Ctrl+X', title: 'Cut' },
  copy: { keys: 'Ctrl+C', title: 'Copy' },
  paste: { keys: 'Ctrl+V', title: 'Paste' },
  selectAll: { keys: 'Ctrl+A', title: 'Select All' },
  minimize: { keys: 'Ctrl+M', title: 'Minimize' },
  closeWindow: { keys: 'Ctrl+W', title: 'Close Window' },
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
