// The webview's context menu is the web showing through (NFR-PLAT-02): only text keeps its Cut, Copy and Paste.
import { TEXT_FIELDS } from './scopes';

const KEEPS_MENU = `${TEXT_FIELDS}, [data-component="CopyableText"]`;

function onContextMenu(e: MouseEvent) {
  if (e.target instanceof Element && e.target.closest(KEEPS_MENU)) return;
  // While developing, Alt (Option) keeps it: Inspect Element is on it.
  if (import.meta.env.DEV && e.altKey) return;
  e.preventDefault();
}

export function listenForContextMenu(target: Window = window) {
  target.addEventListener('contextmenu', onContextMenu);
  return () => target.removeEventListener('contextmenu', onContextMenu);
}
