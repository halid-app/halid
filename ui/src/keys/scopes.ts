// A key belongs to the first scope that binds it, innermost first: so Esc closes a dialog, else goes back.
import type { Screen } from '../domain/types';
import type { AppState } from '../store/app';
import { useData } from '../store/data';
import { focusGiven } from '../store/dom';
import { fastImport, turnAsked } from '../store/import';
import { OVERLAY_IDS, type OverlayId } from '../store/overlays';

/** From focus: components mark regions with data-key-scope. */
const FOCUS_SCOPES = [
  'controlField',
  // The roll page's inline rename: its own ↵ and Esc, inside the text field's.
  'rename',
  'textInput',
  // A focused control's: `controls` brings the other two, and a slider's or a number's `controlNumber` all three (BROUGHT).
  'controlNumber',
  'controls',
  'controlOptions',
  'controlLeave',
  // A button reached with Tab: `buttonLeave` is its Esc.
  'button',
  'buttonLeave',
  'librarySearch',
  'keymapSearch',
  'customStock',
  'stockPicker',
  'tokenList',
  'suggestions',
  // A named library's name field (recipes, presets): its own ↵ and Esc, inside the text field's.
  'nameField',
  'dateField',
  // The import's step: ↵ continues from its text fields too.
  'importForm',
  // A radio group of the import's: the arrows move its choice.
  'importChoice',
  'palette',
] as const;

/** The import's, innermost first; `IN_PLAY` says on which of its steps. */
export const IMPORT_SCOPES = ['importFolder', 'importSetup', 'importRepeat', 'importTurn', 'import'] as const;

/** `selection`: several frames selected in Review; `libraryPages`: where the library's undo acts (§7.4). */
const STATE_SCOPES = [
  'failure',
  'dialog',
  'mode',
  'sleeve',
  'library',
  'roll',
  'libraryPages',
  ...IMPORT_SCOPES,
  'selection',
  'scan',
  'review',
  'edit',
  'global',
] as const;

type DialogScope = `dialog.${OverlayId}`;

export type Scope = (typeof FOCUS_SCOPES)[number] | (typeof STATE_SCOPES)[number] | DialogScope;

const DIALOG_SCOPES: readonly DialogScope[] = OVERLAY_IDS.map((o) => `dialog.${o}` as const);

/** Where the user can rebind keys (FR-KEY-06): not the components' own (FR-KEY-07), nor the Keys dialog's, so no change can lock it. */
export const REBINDABLE: readonly Scope[] = [
  'global',
  'library',
  'roll',
  'libraryPages',
  ...IMPORT_SCOPES,
  'sleeve',
  'selection',
  'scan',
  'review',
  'edit',
  'mode',
  ...DIALOG_SCOPES.filter((d) => d !== 'dialog.keymap' && d !== 'dialog.replaceKeys'),
];

const SCOPES: ReadonlySet<string> = new Set<Scope>([...FOCUS_SCOPES, ...STATE_SCOPES, ...DIALOG_SCOPES]);

/** The search stops here: keys this scope doesn't bind go to the focused element (typing). */
const TERMINAL: ReadonlySet<Scope> = new Set(['textInput']);

const isScope = (s: string): s is Scope => SCOPES.has(s);

export const SCREEN_SCOPES = {
  library: ['library', 'libraryPages', 'global'],
  roll: ['roll', 'libraryPages', 'global'],
  import: [...IMPORT_SCOPES, 'global'],
  scan: ['selection', 'review', 'scan', 'global'],
  detail: ['edit', 'scan', 'global'],
} as const satisfies Record<Screen, readonly Scope[]>;

export const overlayScopes = (o: OverlayId): readonly Scope[] => [`dialog.${o}`, 'dialog', 'global'];

/** A failure takes the window (NFR-REL-03): nothing under it takes a key. */
const FAILURE_SCOPES = ['failure', 'global'] as const;

/** Not Edit's: in a mode the correction keys are off. */
const MODE_SCOPES = ['mode', 'global'] as const;

const SLEEVE_SCOPES = ['sleeve', 'libraryPages', 'global'] as const;

/** Every chain of scopes app state can look a key up in, a focused element's aside. */
export const STATE_CHAINS: readonly (readonly Scope[])[] = [
  ...Object.values(SCREEN_SCOPES),
  FAILURE_SCOPES,
  MODE_SCOPES,
  SLEEVE_SCOPES,
  ...OVERLAY_IDS.map(overlayScopes),
];

type StateFor = Pick<AppState, 'failure' | 'overlay' | 'sleeveOpen' | 'screen' | 'mode' | 'selection' | 'imp'>;

const modeOpen = (st: StateFor) => !!st.mode && st.screen === 'detail';

function onScreen(st: StateFor): readonly Scope[] {
  if (st.failure) return FAILURE_SCOPES;
  if (st.overlay) return overlayScopes(st.overlay);
  if (st.sleeveOpen && st.screen === 'library') return SLEEVE_SCOPES;
  if (modeOpen(st)) return MODE_SCOPES;
  return SCREEN_SCOPES[st.screen];
}

/** A control's ↵, Space, ⇧↵ and Esc are an open mode's (SPEC §7.4), unless a dialog over it has the keys. */
const controlKeys = (st: StateFor) => !!st.overlay || !modeOpen(st);

const BROUGHT: Partial<Record<Scope, readonly Scope[]>> = {
  controls: ['controlOptions', 'controlLeave'],
  controlNumber: ['controls', 'controlOptions', 'controlLeave'],
};

const IN_PLAY: Partial<Record<Scope, (st: StateFor) => boolean>> = {
  selection: (st) => !!st.selection,
  importFolder: (st) => st.imp.step === 'folder',
  // A repeat roll's folder step shows its setup too (FR-IMP-11).
  importSetup: (st) => st.imp.step === 'setup' || fastImport(st.imp, useData.getState()),
  importRepeat: (st) => fastImport(st.imp, useData.getState()),
  importTurn: (st) => turnAsked(st.imp, useData.getState().importFolder.listing),
  controlOptions: controlKeys,
  controlLeave: controlKeys,
  buttonLeave: (st) => !modeOpen(st) && !st.overlay,
};

const inPlay = (st: StateFor) => (s: Scope) => IN_PLAY[s]?.(st) ?? true;

export const stateScopes = (st: StateFor): readonly Scope[] => onScreen(st).filter(inPlay(st));

/** They keep the webview's Cut, Copy and Paste (contextMenu.ts), and index.css lets their text be selected. */
export const TEXT_FIELDS = 'input, textarea';

const isTextEntry = (el: Element) =>
  el instanceof HTMLElement && (el.matches(`${TEXT_FIELDS}, select`) || el.isContentEditable);

/** A field declares the scope of its list only while the list is open. */
function focusScopes(target: EventTarget | null): Scope[] {
  if (!(target instanceof Element)) return [];
  const out: Scope[] = [];
  for (let el: Element | null = target; el; el = el.parentElement) {
    const declared = el.getAttribute('data-key-scope');
    if (declared)
      for (const s of declared.split(/\s+/))
        if (isScope(s)) for (const t of [s, ...(BROUGHT[s] ?? [])]) if (!out.includes(t)) out.push(t);
  }
  if (isTextEntry(target)) out.push('textInput');
  // A button reached with Tab keeps its own Enter and Space, and Esc lets go of it before it goes back.
  else if (target instanceof HTMLButtonElement && target.matches(':focus-visible'))
    out.unshift('button', 'buttonLeave');
  // A dialog's button is Cancel's to Esc, and so is the focus it gave itself (Preferences' first control).
  const closes = focusGiven(target) || (target instanceof HTMLButtonElement && !!target.closest('[data-dlg]'));
  return closes ? out.filter((s) => s !== 'controlLeave') : out;
}

export function placeScopes(target: EventTarget | null, st: StateFor): Scope[] {
  const all = [...focusScopes(target), ...onScreen(st)];
  const stop = all.findIndex((s) => TERMINAL.has(s));
  return stop < 0 ? all : all.slice(0, stop + 1);
}

export const activeScopes = (target: EventTarget | null, st: StateFor): Scope[] =>
  placeScopes(target, st).filter(inPlay(st));
