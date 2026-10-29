// Moving through a list: stopping at its ends, or round it, past the end
// back to the start.

/** The place `i` in a list of `n`, kept to the list: its first or last place past either end. */
export const clampIndex = (i: number, n: number) => Math.max(0, Math.min(n - 1, i));

/** The item `by` places on from `value`, round the list; from before the first when `value` isn't in it. */
export function cycle<T>(list: readonly T[], value: T, by: number): T {
  const n = list.length;
  return list[(((list.indexOf(value) + by) % n) + n) % n];
}
