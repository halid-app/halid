// The display preferences applied (NFR-ACC-01): the theme, as
// `data-contrast` on the page's root, which the high-contrast tokens key on
// (styles/high-contrast.json); and the UI's scale, as the platform's zoom.
// Auto follows the system's contrast setting while the app runs.
import type { Platform } from '../backend/client';
import { isHighContrast } from '../domain/display';
import { useData } from './data';

const MORE_CONTRAST = '(prefers-contrast: more)';

/** Keep the page's theme and scale on the preferences'. Returns the way to stop. */
export function watchDisplay(platform: Pick<Platform, 'setScale' | 'log'>): () => void {
  // Outside a page (a test in node), only the scale.
  const root = typeof document === 'undefined' ? null : document.documentElement;
  const media = typeof matchMedia === 'function' ? matchMedia(MORE_CONTRAST) : null;
  let scale: number | null = null;
  const apply = () => {
    const p = useData.getState().preferences;
    if (!p) return;
    if (root) {
      if (isHighContrast(p.theme, media?.matches ?? false)) root.dataset.contrast = 'high';
      else delete root.dataset.contrast;
    }
    if (p.uiScale !== scale) {
      scale = p.uiScale;
      // The page works at any scale: one it couldn't take is only logged.
      platform.setScale(p.uiScale / 100).catch((e: unknown) => platform.log(`couldn't scale the UI: ${String(e)}`));
    }
  };
  apply();
  const stop = useData.subscribe((s, prev) => {
    if (s.preferences !== prev.preferences) apply();
  });
  media?.addEventListener('change', apply);
  return () => {
    stop();
    media?.removeEventListener('change', apply);
  };
}
