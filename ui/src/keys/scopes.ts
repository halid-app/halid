// Key scopes: which bindings are live. Focus scopes come first (innermost
// first), then the scopes of what's on screen, then `global`. A key runs the
// first enabled binding found. Inner scopes shadow outer ones, which is how
// "Esc closes the dialog, otherwise goes back" works without special cases.
import type { Screen } from '../domain/types';
import type { AppState } from '../store/app';

export const SCOPES = [
  // From focus: components mark regions with data-key-scope.
  'textInput',
  'button',
  'librarySearch',
  'customStock',
  'stockPicker',
  'dateField',
  'palette',
  // From state.
  'dialog',
  'dialog.export',
  'dialog.remove',
  'dialog.delVar',
  'dialog.keys',
  'sleeve',
  'library',
  'roll',
  'import',
  'scan',
  'review',
  'edit',
  'global',
] as const;

export type Scope = (typeof SCOPES)[number];

/** The search stops here: keys this scope doesn't bind go to the focused element (typing). */
const TERMINAL: ReadonlySet<Scope> = new Set(['textInput']);

export const isScope = (s: string): s is Scope => (SCOPES as readonly string[]).includes(s);

/** The scopes of a page, most specific first. */
export function screenScopes(screen: Screen): Scope[] {
  switch (screen) {
    case 'library':
      return ['library', 'global'];
    case 'roll':
      return ['roll', 'global'];
    case 'import':
      return ['import', 'global'];
    case 'scan':
      return ['review', 'scan', 'global'];
    case 'detail':
      return ['edit', 'scan', 'global'];
  }
}

/** Scopes from app state: an open dialog or sleeve page shadows the page underneath. */
export function stateScopes(st: Pick<AppState, 'overlay' | 'sleeveOpen' | 'screen'>): Scope[] {
  if (st.overlay) return [`dialog.${st.overlay}`, 'dialog', 'global'];
  if (st.sleeveOpen && st.screen === 'library') return ['sleeve', 'global'];
  return screenScopes(st.screen);
}

const isTextEntry = (el: Element) =>
  el instanceof HTMLElement &&
  (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable);

/** Scopes from the focused element and its ancestors' data-key-scope attributes. */
export function focusScopes(target: EventTarget | null): Scope[] {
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
export function activeScopes(
  target: EventTarget | null,
  st: Pick<AppState, 'overlay' | 'sleeveOpen' | 'screen'>,
): Scope[] {
  const all = [...focusScopes(target), ...stateScopes(st)];
  const stop = all.findIndex((s) => TERMINAL.has(s));
  return stop < 0 ? all : all.slice(0, stop + 1);
}
