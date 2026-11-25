// The moves and the release go to the window, so a drag holds when the pointer leaves what was pressed.

/** Its moves and release get the drag's own `run`: what it changes is one step to undo (domain/runs.ts). */
export function drag(move: (e: MouseEvent, run: symbol) => void, up?: (e: MouseEvent, run: symbol) => void) {
  const run = Symbol('drag');
  const moved = (e: MouseEvent) => move(e, run);
  const end = (e: MouseEvent) => {
    window.removeEventListener('mousemove', moved);
    window.removeEventListener('mouseup', end);
    up?.(e, run);
  };
  window.addEventListener('mousemove', moved);
  window.addEventListener('mouseup', end);
}
