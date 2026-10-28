// The few imperative DOM effects the app needs (focus moves after a pick,
// dropping focus when a popover closes). Kept in one place so the store and
// key handler stay testable: in tests these are no-ops on a bare document.
import { PRIMARY } from './overlays';
import type { DateField, PickerTarget } from './pickers';

export const focusById = (id: string, delay = 0) =>
  setTimeout(() => {
    const el = document.getElementById(id);
    el?.focus();
  }, delay);

export const blurActive = () => {
  const el = document.activeElement;
  if (el instanceof HTMLElement) el.blur();
};

/** An id, written to go in a CSS selector. */
export const cssEscape = (id: string) => (typeof CSS !== 'undefined' && CSS.escape ? CSS.escape(id) : id);

/** Focus a setting's control (Edit's sidebar, Preferences, the export dialog's settings), by its control. */
export const focusControl = (control: string) =>
  document.querySelector<HTMLElement>(`[data-ctl="${cssEscape(control)}"]`)?.focus();

/** A text field, focused with its text selected: ready to be typed over. */
export const selectField = (id: string) =>
  setTimeout(() => {
    const el = document.getElementById(id);
    if (el instanceof HTMLInputElement) {
      el.focus();
      el.select();
    }
  }, 0);

/** A text field's text back to what it started with. */
export const resetField = (id: string) => {
  const el = document.getElementById(id);
  if (el instanceof HTMLInputElement) el.value = el.defaultValue;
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
  /** A named library's list (recipes, export presets), and the selected item's name field. */
  namedList: 'named-list',
  namedName: 'named-name',
  /** The roll page's inline rename. */
  renameInput: 'rename-input',
  /** A date picker's field: its target's start or end. */
  dateInput: (target: PickerTarget, field: DateField) => `${target}-${field}`,
  /** Each overlay's main element, focused as it opens (store/overlays.ts). */
  dialogPrimary: PRIMARY,
  /** The export dialog's blocked button, and its Settings toggle. */
  exportFix: 'dlg-xfix',
  exportSettings: 'dlg-xs-toggle',
} as const;
