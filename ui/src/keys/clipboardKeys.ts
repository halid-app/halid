// Copy and Paste's keys: the native menu's on macOS (menuKeys.ts), the
// browser's elsewhere. Not key-map bindings: see clipboard.ts.
import { formatKeys, parseKeys } from './chord';
import { MENU_ITEMS } from './menuKeys';

export const CLIPBOARD = { copy: MENU_ITEMS.copy.keys, paste: MENU_ITEMS.paste.keys };

/** "Ctrl V", as key caps read. */
export const clipboardLabel = (which: keyof typeof CLIPBOARD) => formatKeys(parseKeys(CLIPBOARD[which]));
