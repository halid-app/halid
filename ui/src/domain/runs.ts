// What one step to undo is (FR-LAB-11): a run of changes. A key's run lasts
// while it's held or pressed again within a second; a drag's, from the
// press to the release. Another change ends it.

/** How soon a key's next press must come to join its run. */
export const RUN_MS = 1000;

/** What a run is of: what a key changes (a control on a frame, a corner), or one drag (lib/drag.ts). */
export type RunId = string | symbol;

/** A run's last change, while the run can go on. */
export interface Run {
  id: RunId;
  /** When, in ms. */
  at: number;
}

/** Whether a change of `id` at `now` continues `last`'s run: `held` is a key's auto-repeat, or a drag. */
export const continues = (last: Run | null, id: RunId, held: boolean, now: number) =>
  last?.id === id && (held || now - last.at < RUN_MS);
