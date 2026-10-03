// Copy and Paste's keys: the native menu's on macOS (app/menu.json; menu.test.ts
// checks they agree), the browser's elsewhere. Not key-map bindings: see clipboard.ts.
import { formatKeys, parseKeys } from './chord';

export const CLIPBOARD = { copy: 'Ctrl+C', paste: 'Ctrl+V' } as const;

/** "Ctrl V", as key caps read. */
export const clipboardLabel = (which: keyof typeof CLIPBOARD) => formatKeys(parseKeys(CLIPBOARD[which]));
