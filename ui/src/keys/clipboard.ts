// Copy and Paste are the clipboard's keys, not key-map bindings: on macOS
// they're the native menu's (app/menu.json), elsewhere the browser's. In
// Review and Edit Copy keeps a frame's settings, and in Edit Paste gives
// them to the frame (FR-ROLL-01). Review changes no frame (FR-LAB-20), so
// there Paste points to Edit, as the keys that change a frame do. Text
// fields keep their own, and Copy copies text the user selected
// (CopyableText, NFR-PLAT-02).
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
