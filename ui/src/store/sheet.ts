// The shortcut sheet (`?`): it opens over whatever overlay is open, which stays as it was; what it shows is keys/sheet.ts's.
import type { Scope } from '../keys/scopes';
import type { OverlayHost } from './overlays';
import type { SliceHost } from './slice';

export interface SheetState {
  /** While the sheet is open: the scopes in play where `?` was pressed, and the search. */
  sheet: { context: Scope[]; q: string } | null;
}

export const initialSheet = (): SheetState => ({ sheet: null });

export interface SheetActions {
  openSheet(context: Scope[]): void;
  setSheetQuery(q: string): void;
}

export interface SheetHost extends SliceHost<SheetState>, OverlayHost<'keys', Partial<SheetState>> {}

export function sheetActions(host: SheetHost): SheetActions {
  return {
    openSheet(context) {
      host.open('keys', { sheet: { context, q: '' } });
    },
    setSheetQuery(q) {
      const sheet = host.state().sheet;
      if (sheet) host.set({ sheet: { ...sheet, q } });
    },
  };
}
