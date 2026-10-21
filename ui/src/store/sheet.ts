// The shortcut sheet (`?`), a slice of the app store: where it was opened,
// the overlay it took the place of, and what's typed in its search. What it
// shows is keys/sheet.ts's.
import type { Scope } from '../keys/scopes';
import type { Overlay } from './app';

export interface SheetState {
  /** While the sheet is open: the scopes in play where `?` was pressed, the overlay it covers, the search. */
  sheet: { context: Scope[]; back: Overlay; q: string } | null;
}

export const initialSheet = (): SheetState => ({ sheet: null });

export interface SheetActions {
  /** Open the sheet for `context`, over whatever overlay is open. */
  openSheet(context: Scope[]): void;
  /** Close it, back to the overlay it covered. */
  closeSheet(): void;
  setSheetQuery(q: string): void;
}

/** What the sheet needs from the app store it lives in. */
export interface SheetHost {
  state(): SheetState & { overlay: Overlay };
  set(p: Partial<SheetState> & { overlay?: Overlay }): void;
}

export function sheetActions(host: SheetHost): SheetActions {
  return {
    openSheet(context) {
      // Not through setOverlay: what the covered overlay was doing stays, to come back to.
      host.set({ sheet: { context, back: host.state().overlay, q: '' }, overlay: 'keys' });
    },
    closeSheet() {
      host.set({ overlay: host.state().sheet?.back ?? null, sheet: null });
    },
    setSheetQuery(q) {
      const sheet = host.state().sheet;
      if (sheet) host.set({ sheet: { ...sheet, q } });
    },
  };
}
