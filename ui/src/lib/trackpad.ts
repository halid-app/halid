// A trackpad over an element: a pinch zooms about its point, two fingers
// pan. WebKit (macOS) reports a pinch as gesture events, Chromium (Windows'
// WebView2) and WebKitGTK as wheel events with Ctrl held, as a mouse wheel
// with Ctrl is too. Either way the webview never zooms the page itself.

/** What the element allows now: read at each event. */
export interface TrackpadCan {
  zooms: boolean;
  pans: boolean;
}

export interface TrackpadActions {
  /** Zoom by `factor` about `point`, in the element's CSS pixels. */
  pinch(factor: number, point: [number, number]): void;
  /** Move the view by CSS pixels. */
  pan(dx: number, dy: number): void;
}

/** WebKit's non-standard pinch, with its scale since the gesture began. */
interface GestureEvent extends UIEvent {
  scale: number;
  clientX: number;
  clientY: number;
}

/** A Ctrl+wheel's step at most, either way: a mouse wheel's notch is far larger than a pinch's. */
const MAX_DELTA = 50;
/** How much a pixel of Ctrl+wheel zooms. */
const PER_PIXEL = 0.01;

const pixels = (e: WheelEvent, delta: number) =>
  delta * (e.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16 : e.deltaMode === WheelEvent.DOM_DELTA_PAGE ? 800 : 1);

export function listenForTrackpad(el: HTMLElement, can: () => TrackpadCan, act: TrackpadActions): () => void {
  const point = (e: { clientX: number; clientY: number }): [number, number] => {
    const r = el.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };
  // WebKit can send a pinch both ways: inside a gesture, the wheel's copy is ignored.
  let gesture: number | null = null;
  const onWheel = (e: WheelEvent) => {
    if (e.ctrlKey) {
      e.preventDefault();
      if (gesture !== null || !can().zooms) return;
      const delta = Math.max(-MAX_DELTA, Math.min(MAX_DELTA, pixels(e, e.deltaY)));
      act.pinch(Math.exp(-delta * PER_PIXEL), point(e));
    } else if (can().pans) {
      e.preventDefault();
      act.pan(pixels(e, e.deltaX), pixels(e, e.deltaY));
    }
  };
  const onGestureStart = (e: Event) => {
    e.preventDefault();
    gesture = 1;
  };
  const onGestureChange = (e: Event) => {
    e.preventDefault();
    const g = e as GestureEvent;
    if (gesture !== null && can().zooms && g.scale > 0) act.pinch(g.scale / gesture, point(g));
    gesture = g.scale;
  };
  const onGestureEnd = (e: Event) => {
    e.preventDefault();
    gesture = null;
  };
  el.addEventListener('wheel', onWheel, { passive: false });
  el.addEventListener('gesturestart', onGestureStart);
  el.addEventListener('gesturechange', onGestureChange);
  el.addEventListener('gestureend', onGestureEnd);
  return () => {
    el.removeEventListener('wheel', onWheel);
    el.removeEventListener('gesturestart', onGestureStart);
    el.removeEventListener('gesturechange', onGestureChange);
    el.removeEventListener('gestureend', onGestureEnd);
  };
}
