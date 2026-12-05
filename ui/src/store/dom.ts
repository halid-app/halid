// The DOM effects the store needs, in one place: in tests they're no-ops on a bare document.
import { PRIMARY } from './overlays';
import type { DateField, PickerTarget } from './pickers';

export const focusById = (id: string, delay = 0) =>
  setTimeout(() => {
    const el = document.getElementById(id);
    el?.focus();
  }, delay);

/** Focus leaves the focused element: in a dialog, to the dialog itself, as its focus is trapped and its keys are its own. */
export const blurActive = () => {
  const el = document.activeElement;
  if (!(el instanceof HTMLElement)) return;
  const dialog = el.parentElement?.closest<HTMLElement>('[data-dlg]');
  if (dialog) dialog.focus();
  else el.blur();
};

/** Where a dialog put focus as it opened, until it moves: the person chose nothing there to let go of. */
let given: Element | null = null;

const moved = (e: FocusEvent) => {
  if (e.target === given) return;
  given = null;
  document.removeEventListener('focusin', moved);
};

export function giveFocus(el: HTMLElement) {
  el.focus();
  given = el;
  document.addEventListener('focusin', moved);
}

export const focusGiven = (el: EventTarget | null) => !!el && el === given;

export const cssEscape = (id: string) => (typeof CSS !== 'undefined' && CSS.escape ? CSS.escape(id) : id);

/** The import's choice whose radio group has focus (`data-choice`), if one has. */
export const focusedChoice = () =>
  document.activeElement?.closest('[data-choice]')?.getAttribute('data-choice') ?? null;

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

export const resetField = (id: string) => {
  const el = document.getElementById(id);
  if (el instanceof HTMLInputElement) el.value = el.defaultValue;
};

/** The element ids that other parts of the app focus by name. */
export const IDS = {
  librarySearch: 'lib-search',
  rollName: 'roll-name',
  paletteInput: 'palette-input',
  sheetSearch: 'sheet-search',
  keymapSearch: 'keymap-search',
  setupList: 'setup-list',
  setupName: 'setup-name',
  /** Recipes and export presets. */
  namedList: 'named-list',
  namedName: 'named-name',
  renameInput: 'rename-input',
  sleevePage: 'sleeve-page',
  dateInput: (target: PickerTarget, field: DateField) => `${target}-${field}`,
  /** Each overlay's main element, focused as it opens (store/overlays.ts). */
  dialogPrimary: PRIMARY,
  exportFix: 'dlg-xfix',
  exportSettings: 'dlg-xs-toggle',
} as const;
