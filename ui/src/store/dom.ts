// The few imperative DOM effects the app needs (focus moves after a pick,
// dropping focus when a popover closes). Kept in one place so the store and
// key handler stay testable: in tests these are no-ops on a bare document.

export const focusById = (id: string, delay = 0) =>
  setTimeout(() => {
    const el = document.getElementById(id);
    el?.focus();
  }, delay);

export const blurActive = () => {
  const el = document.activeElement;
  if (el instanceof HTMLElement) el.blur();
};

/** The element ids that other parts of the app focus by name. */
export const IDS = {
  librarySearch: 'lib-search',
  rollName: 'roll-name',
  paletteInput: 'palette-input',
  /** The shortcut sheet's search. */
  sheetSearch: 'sheet-search',
  /** The Keys dialog's search (FR-KEY-06). */
  keymapSearch: 'keymap-search',
  /** The setup library's list, and the selected setup's name field. */
  setupList: 'setup-list',
  setupName: 'setup-name',
  /** The recipe library's list, and the selected recipe's name field. */
  recipeList: 'recipe-list',
  recipeName: 'recipe-name',
  /** The roll page's inline rename. */
  renameInput: 'rename-input',
  dateInput: (t: 'roll' | 'imp', field: 'from' | 'to') => `${t}-${field}`,
  dialogPrimary: {
    delVar: 'dlg-delvar',
    remove: 'dlg-remove',
    export: 'dlg-export',
    keys: 'dlg-keys',
    prefs: 'dlg-prefs',
    keymap: 'dlg-keymap',
    help: 'dlg-help',
    guide: 'dlg-guide',
    welcome: 'dlg-welcome',
    licences: 'dlg-licences',
    confirmSetup: 'dlg-setup-ok',
    removeScan: 'dlg-rmscan',
    relinkNotice: 'dlg-relink-ok',
    relinkError: 'dlg-relink-another',
    paste: 'dlg-paste',
    queue: 'dlg-queue',
    quit: 'dlg-quit',
  },
  /** The export dialog's blocked button, and its Settings toggle. */
  exportFix: 'dlg-xfix',
  exportSettings: 'dlg-xs-toggle',
} as const;
