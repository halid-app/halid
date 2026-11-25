import type { Theme } from '../backend/contract.gen';

/** In CSS pixels: a 1920×1080 screen at 200%, less the system's bars and the window's title (NFR-ACC-01). */
export const MIN_PAGE = { width: 960, height: 500 } as const;

export const isHighContrast = (theme: Theme, systemWantsMore: boolean) =>
  theme === 'highContrast' || (theme === 'auto' && systemWantsMore);
