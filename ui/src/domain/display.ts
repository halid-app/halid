import type { Theme } from '../backend/contract.gen';

/** In CSS pixels: a 1920×1080 screen at 200%, less the system's bars and the window's title (NFR-ACC-01). */
export const MIN_PAGE = { width: 960, height: 500 } as const;

interface Placed {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Where a window goes to lie in the area, moved no further than it must; one bigger than the area keeps to its top-left. */
export function onScreen(window: Placed, area: Placed): { x: number; y: number } {
  const along = (at: number, size: number, start: number, room: number) =>
    Math.max(start, Math.min(at, start + room - size));
  return {
    x: along(window.x, window.width, area.x, area.width),
    y: along(window.y, window.height, area.y, area.height),
  };
}

export const isHighContrast = (theme: Theme, systemWantsMore: boolean) =>
  theme === 'highContrast' || (theme === 'auto' && systemWantsMore);
