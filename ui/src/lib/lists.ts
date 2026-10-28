// Moving through a list: round it, past the end back to the start.

/** The item `by` places on from `value`, round the list; from before the first when `value` isn't in it. */
export function cycle<T>(list: readonly T[], value: T, by: number): T {
  const n = list.length;
  return list[(((list.indexOf(value) + by) % n) + n) % n];
}
