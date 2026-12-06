// Edit's filmstrip (FR-LAB-01): the library's film, under the picture in a window tall enough to spare its height.
import { THUMB_STRIP } from './libraryLayout';

const FILMSTRIP = { thumb: 52, pad: 12, minWindow: 700 } as const;

/** A thumbnail's height. */
export const FILMSTRIP_THUMB = FILMSTRIP.thumb;

/** A window shorter than this, in CSS pixels, keeps its height for the picture. */
export const FILMSTRIP_MIN_WINDOW = FILMSTRIP.minWindow;

/** The filmstrip's height in a window `winH` high: its thumbnails, the sprockets or plain edge, the edge print and its padding; none in a short window. */
export const filmstripHeight = (winH: number, sprockets: boolean) =>
  winH < FILMSTRIP.minWindow
    ? 0
    : FILMSTRIP.thumb +
      (sprockets ? 2 * THUMB_STRIP.sprockets : THUMB_STRIP.plainEdge) +
      THUMB_STRIP.edgePrint +
      FILMSTRIP.pad;
