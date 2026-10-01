// Development builds log, per frame, the time from a correction keypress
// until its new image is on screen (#13): the baseline for #16. Production
// builds do nothing.
import type { FrameId } from './contract.gen';

const pressed = new Map<FrameId, number>();

/** A key changed this frame. */
export function changed(frame: FrameId) {
  if (import.meta.env.DEV) pressed.set(frame, performance.now());
}

/** A new image of this frame was decoded. */
export function shown(frame: FrameId, size: 'tile' | 'detail') {
  if (!import.meta.env.DEV) return;
  const t = pressed.get(frame);
  if (t === undefined) return;
  console.debug(`[latency] ${frame} ${size}: ${(performance.now() - t).toFixed(1)} ms`);
  if (size === 'detail') pressed.delete(frame);
}
