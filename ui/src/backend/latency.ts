// Development builds log, per frame, the time from a correction key until its new image is on screen.
import type { FrameId } from './contract.gen';

const pressed = new Map<FrameId, number>();

export function changed(frame: FrameId) {
  if (import.meta.env.DEV) pressed.set(frame, performance.now());
}

export function shown(frame: FrameId, size: 'tile' | 'detail' | 'own size') {
  if (!import.meta.env.DEV) return;
  const t = pressed.get(frame);
  if (t === undefined) return;
  console.debug(`[latency] ${frame} ${size}: ${(performance.now() - t).toFixed(1)} ms`);
  if (size !== 'tile') pressed.delete(frame);
}
