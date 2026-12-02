// What an undo or redo says it did (FR-LAB-11): the change, and the frames it was on.
import type { Change, FilmType } from '../backend/contract.gen';
import { frameRanges } from './ranges';
import { correctionsText } from './steps';

/** "Undid accept on frame 14", "Redid D+2 on frames 3–5", "Undid a change to every frame". */
export function steppedText(undo: boolean, frames: readonly number[], change: Change, film: FilmType): string {
  const verb = undo ? 'Undid' : 'Redid';
  const on = frames.length === 1 ? `on frame ${frames[0]}` : `on frames ${frameRanges(frames)}`;
  switch (change.type) {
    case 'accept':
    case 'skip':
    case 'unaccept':
    case 'unskip':
      return `${verb} ${change.type} ${on}`;
    case 'steps':
      return `${verb} ${correctionsText(film, change.by)} ${on}`;
    case 'frames':
      return `${verb} a change ${on}`;
    case 'variant':
      return `${verb} a change to every frame`;
  }
}
