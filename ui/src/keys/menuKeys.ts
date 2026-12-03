// The native menu's shortcuts (app/menu.json, macOS) in the key map's notation: a remapping can't take them.
import type { CommandId } from '../commands';

export const MENU_ITEMS: Readonly<Record<string, { keys: string; title: string }>> = {
  settings: { keys: 'Ctrl+,', title: 'Preferences…' },
  help: { keys: 'Ctrl+?', title: 'Halid Help' },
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

/** The key map runs these too, for Windows and Linux, which have no menu bar. */
export const MENU_COMMANDS: Readonly<Record<string, CommandId>> = {
  quit: 'app.quit',
  settings: 'prefs.open',
  help: 'help.open',
};

/** The UI's own menu items (Help, Check for Updates…): the app sends their names. */
export const MENU_RUNS: Readonly<Record<string, CommandId>> = {
  checkUpdates: 'updates.check',
  settings: 'prefs.open',
  help: 'help.open',
  guide: 'guide.open',
  shortcuts: 'shortcuts.toggle',
  welcome: 'welcome.open',
  whatsNew: 'whatsNew.open',
  report: 'help.report',
};
