// The display (NFR-ACC-01): the smallest page the layout is made for, and
// when the theme is high contrast.
import type { Theme } from '../backend/contract.gen';

/**
 * The smallest page the layout is made for, in CSS pixels: a 1920×1080
 * screen at 200%, less the system's bars and the window's title. The
 * window's minimum is this at the UI's scale (app/tauri.conf.json's at 100%).
 */
export const MIN_PAGE = { width: 960, height: 500 } as const;

/** Whether a theme is high contrast, given whether the system asks for more contrast. */
export const isHighContrast = (theme: Theme, systemWantsMore: boolean) =>
  theme === 'highContrast' || (theme === 'auto' && systemWantsMore);
