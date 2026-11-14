// A mouse drag from a press: the moves and the release go to the window,
// so the drag holds when the pointer leaves what was pressed.

/**
 * Follow a drag. Its moves and its release get the drag's own `run`, new
 * for each drag: what it changes is one step to undo (domain/runs.ts).
 */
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
