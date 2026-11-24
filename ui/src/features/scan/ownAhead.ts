// Edit's next frame on the CPU at the size it will fit at, fetched once the
// frame on show has its own (SPEC §9.4), as the GPU's renderer fetches its
// sharp density: the engine makes it and keeps it, and stepped to, the frame
// asks for it and finds it made.
import { backend, type FrameRef } from '../../backend';
import type { Size } from '../../domain/shape';

interface Ahead {
  ref: FrameRef;
  rev: number;
  px: Size;
}

let next: Ahead | null = null;
let onShow = false;

/** Fetch the next frame once the frame on show has its own size: never in its way. */
function fetchNext() {
  if (!next || !onShow) return;
  const { ref, rev, px } = next;
  next = null;
  new Image().src = backend().previews.ahead(ref, rev, px).src;
}

export const ownAhead = {
  /** The next frame to fetch at its own size, or none (not at fit, or no next frame). */
  prefetch(ahead: Ahead | null) {
    next = ahead;
    fetchNext();
  },
  /** Whether the frame on show has its own size on show. */
  showing(on: boolean) {
    onShow = on;
    fetchNext();
  },
};
