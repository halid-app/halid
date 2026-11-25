// Copy and Paste are the clipboard's keys, not bindings: the native menu's on macOS, elsewhere the browser's.
import { runRef, type CommandId } from '../commands';
import { useApp } from '../store/app';
import { activeScopes, type Scope } from './scopes';

type Clipboard = 'copy' | 'paste';

/** What each runs, by the first of its scopes in play, as a key's binding is found. */
const RUNS: Record<Clipboard, readonly (readonly [Scope, CommandId])[]> = {
  copy: [['scan', 'frame.copySettings']],
  paste: [
    ['edit', 'frame.paste'],
    ['review', 'review.pointToEdit'],
  ],
};

const textSelected = () => !(document.getSelection()?.isCollapsed ?? true);

const handle = (which: Clipboard) => (e: Event) => {
  const scopes = activeScopes(document.activeElement, useApp.getState());
  if (scopes.includes('textInput') || (which === 'copy' && textSelected())) return;
  const found = scopes.flatMap((scope) => RUNS[which].filter(([s]) => s === scope))[0];
  if (found && runRef(found[1])) e.preventDefault();
};

export function listenForClipboard(target: Window = window) {
  const copy = handle('copy');
  const paste = handle('paste');
  target.addEventListener('copy', copy);
  target.addEventListener('paste', paste);
  return () => {
    target.removeEventListener('copy', copy);
    target.removeEventListener('paste', paste);
  };
}
