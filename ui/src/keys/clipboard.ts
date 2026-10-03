// Copy and Paste are the clipboard's keys, not key-map bindings: on macOS
// they're the native menu's (app/menu.json), elsewhere the browser's. In
// Review and Edit they copy and paste a frame's settings (FR-ROLL-01);
// text fields keep their own.
import { runCommand } from '../commands';
import { useApp } from '../store/app';
import { activeScopes } from './scopes';

const handle = (command: 'frame.copySettings' | 'frame.paste') => (e: Event) => {
  const scopes = activeScopes(document.activeElement, useApp.getState());
  if (!scopes.includes('scan') || scopes.includes('textInput')) return;
  if (runCommand(command)) e.preventDefault();
};

/** Wire Copy and Paste to the window; returns the cleanup. */
export function listenForClipboard(target: Window = window) {
  const copy = handle('frame.copySettings');
  const paste = handle('frame.paste');
  target.addEventListener('copy', copy);
  target.addEventListener('paste', paste);
  return () => {
    target.removeEventListener('copy', copy);
    target.removeEventListener('paste', paste);
  };
}
