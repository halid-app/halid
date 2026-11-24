// Key scopes: which bindings are live. Focus scopes come first (innermost
// first), then the scopes of what's on screen, then `global`. A key runs the
// first enabled binding found. Inner scopes shadow outer ones, which is how
// "Esc closes the dialog, otherwise goes back" works without special cases.
import type { Screen } from '../domain/types';
import type { AppState } from '../store/app';
import { OVERLAY_IDS, type OverlayId } from '../store/overlays';

/** From focus: components mark regions with data-key-scope. */
const FOCUS_SCOPES = [
  'controlField',
  // The roll page's inline rename: its own ↵ and Esc, inside the text field's.
  'rename',
  'textInput',
  'controls',
  'button',
  'librarySearch',
  'keymapSearch',
  'customStock',
  'stockPicker',
  // The file name field, its token list open (TokenCompletion).
  'tokenList',
  // A camera or lens field, its suggestions open (FR-LIB-06).
  'suggestions',
  // A named library's name field (recipes, presets): its own ↵ and Esc, inside the text field's.
  'nameField',
  'dateField',
  'palette',
] as const;

/** From state: every dialog's, a mode's, the sleeve page's, the pages', and everywhere's. */
const STATE_SCOPES = [
  'dialog',
  'mode',
  'sleeve',
  'library',
  'roll',
  'import',
  'scan',
  'review',
  'edit',
  'global',
] as const;

/** An overlay's own keys (store/overlays.ts). */
type DialogScope = `dialog.${OverlayId}`;

export type Scope = (typeof FOCUS_SCOPES)[number] | (typeof STATE_SCOPES)[number] | DialogScope;

export const DIALOG_SCOPES: readonly DialogScope[] = OVERLAY_IDS.map((o) => `dialog.${o}` as const);

const SCOPES: ReadonlySet<string> = new Set<Scope>([...FOCUS_SCOPES, ...STATE_SCOPES, ...DIALOG_SCOPES]);

/** The search stops here: keys this scope doesn't bind go to the focused element (typing). */
const TERMINAL: ReadonlySet<Scope> = new Set(['textInput']);

const isScope = (s: string): s is Scope => SCOPES.has(s);

/** The scopes of a page, most specific first. */
export const SCREEN_SCOPES = {
  library: ['library', 'global'],
  roll: ['roll', 'global'],
  import: ['import', 'global'],
  scan: ['review', 'scan', 'global'],
  detail: ['edit', 'scan', 'global'],
} as const satisfies Record<Screen, readonly Scope[]>;

/** An open overlay's: its own keys, then every dialog's (Esc closes it), then everywhere's. */
export const overlayScopes = (o: OverlayId): readonly Scope[] => [`dialog.${o}`, 'dialog', 'global'];

/** A mode open in Edit: ↵ applies it, and the correction keys are off. */
const MODE_SCOPES = ['mode', 'global'] as const;

/** The sleeve page, open over the library. */
const SLEEVE_SCOPES = ['sleeve', 'global'] as const;

/** Every chain of scopes app state can look a key up in, a focused element's aside. */
export const STATE_CHAINS: readonly (readonly Scope[])[] = [
  ...Object.values(SCREEN_SCOPES),
  MODE_SCOPES,
  SLEEVE_SCOPES,
  ...OVERLAY_IDS.map(overlayScopes),
];

type StateFor = Pick<AppState, 'overlay' | 'sleeveOpen' | 'screen' | 'mode'>;

/**
 * Scopes from app state: an open dialog or sleeve page shadows the page
 * underneath, and so does a mode open in Edit.
 */
export function stateScopes(st: StateFor): readonly Scope[] {
  if (st.overlay) return overlayScopes(st.overlay);
  if (st.sleeveOpen && st.screen === 'library') return SLEEVE_SCOPES;
  if (st.mode && st.screen === 'detail') return MODE_SCOPES;
  return SCREEN_SCOPES[st.screen];
}

/**
 * Text fields: they take the keys typed (as a select and editable text do)
 * and keep the webview's Cut, Copy and Paste (contextMenu.ts). index.css
 * lets their text be selected.
 */
export const TEXT_FIELDS = 'input, textarea';

const isTextEntry = (el: Element) =>
  el instanceof HTMLElement && (el.matches(`${TEXT_FIELDS}, select`) || el.isContentEditable);

/** Scopes from the focused element and its ancestors' data-key-scope attributes. */
function focusScopes(target: EventTarget | null): Scope[] {
  if (!(target instanceof Element)) return [];
  const out: Scope[] = [];
  for (let el: Element | null = target; el; el = el.parentElement) {
    const declared = el.getAttribute('data-key-scope');
    if (declared) for (const s of declared.split(/\s+/)) if (isScope(s) && !out.includes(s)) out.push(s);
  }
  if (isTextEntry(target)) out.push('textInput');
  // A button reached with Tab keeps its own Enter and Space.
  else if (target instanceof HTMLButtonElement && target.matches(':focus-visible')) out.unshift('button');
  return out;
}

/** Every scope in play for a key event, in lookup order, cut at the first terminal scope. */
export function activeScopes(target: EventTarget | null, st: StateFor): Scope[] {
  const all = [...focusScopes(target), ...stateScopes(st)];
  const stop = all.findIndex((s) => TERMINAL.has(s));
  return stop < 0 ? all : all.slice(0, stop + 1);
}
