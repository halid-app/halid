// A double-click that opens a page ends there: its second click doesn't act on what the new page put under the pointer (NFR-PLAT-02).
const EVENTS = ['mousedown', 'mouseup', 'click', 'dblclick'] as const;

export function listenForCarriedClicks(screen: () => unknown, target: Window = window) {
  let started: unknown;
  const onEvent = (e: MouseEvent) => {
    if (e.type === 'mousedown' && e.detail <= 1) started = screen();
    else if (e.detail > 1 && screen() !== started) {
      e.stopPropagation();
      e.preventDefault();
    }
  };
  for (const t of EVENTS) target.addEventListener(t, onEvent, true);
  return () => {
    for (const t of EVENTS) target.removeEventListener(t, onEvent, true);
  };
}
