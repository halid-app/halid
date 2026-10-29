// The command palette (`:`, `Ctrl K`), a slice of the app store: open or
// not, the query typed and the command chosen. What it lists is
// commands/palette.ts's.
import type { OverlayHost } from './overlays';
import type { SliceHost } from './slice';

export interface PaletteState {
  palette: { open: boolean; q: string; hi: number };
}

export const initialPalette = (): PaletteState => ({ palette: { open: false, q: '', hi: 0 } });

export interface PaletteActions {
  openPalette(): void;
  closePalette(): void;
  setPaletteQuery(q: string): void;
  setPaletteHi(hi: number): void;
}

/** What the palette needs from the app store it lives in. */
export interface PaletteHost
  extends SliceHost<PaletteState>, Pick<OverlayHost<never, Partial<PaletteState>>, 'close'> {}

export function paletteActions(host: PaletteHost): PaletteActions {
  const palette = () => host.state().palette;
  return {
    openPalette() {
      // It takes the place of any overlay.
      host.close({ palette: { open: true, q: '', hi: 0 } });
    },
    closePalette() {
      host.set({ palette: { ...palette(), open: false } });
    },
    setPaletteQuery(q) {
      host.set({ palette: { ...palette(), q, hi: 0 } });
    },
    setPaletteHi(hi) {
      host.set({ palette: { ...palette(), hi } });
    },
  };
}
