// A mouse drag from a press: the moves and the release go to the window,
// so the drag holds when the pointer leaves what was pressed.

export function drag(move: (e: MouseEvent) => void, up?: (e: MouseEvent) => void) {
  const end = (e: MouseEvent) => {
    window.removeEventListener('mousemove', move);
    window.removeEventListener('mouseup', end);
    up?.(e);
  };
  window.addEventListener('mousemove', move);
  window.addEventListener('mouseup', end);
}
