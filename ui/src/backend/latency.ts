// Development builds log, per frame, the time from a correction keypress
// until its new image is on screen. Production builds do nothing.
import type { FrameId } from './contract.gen';

const pressed = new Map<FrameId, number>();

/** A key changed this frame. */
export function changed(frame: FrameId) {
  if (import.meta.env.DEV) pressed.set(frame, performance.now());
}

/** A new image of this frame was decoded: its tile, or one at full detail. */
export function shown(frame: FrameId, size: 'tile' | 'detail' | 'own size') {
  if (!import.meta.env.DEV) return;
  const t = pressed.get(frame);
  if (t === undefined) return;
  console.debug(`[latency] ${frame} ${size}: ${(performance.now() - t).toFixed(1)} ms`);
  if (size !== 'tile') pressed.delete(frame);
}
