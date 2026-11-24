// The webview's own context menu (Reload, Back, Inspect Element) is the web
// showing through (NFR-PLAT-02). Right-click, the Menu key and Shift F10
// open nothing, except where the menu's Cut, Copy and Paste are wanted:
// text fields, and text worth copying (CopyableText).
import { TEXT_FIELDS } from './scopes';

/** What keeps the webview's menu. */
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
