// Edit's filmstrip (FR-LAB-01): the library's film, its thumbnails smaller in a short window.
import { THUMB_STRIP } from './libraryLayout';

const FILMSTRIP = { thumb: 52, shortThumb: 34, shortBelow: 700, pad: 12 } as const;

/** A thumbnail's height. */
export const filmstripThumb = (winH: number) => (winH < FILMSTRIP.shortBelow ? FILMSTRIP.shortThumb : FILMSTRIP.thumb);

/** The filmstrip's height: its thumbnails, the sprockets or plain edge, the edge print and its padding. */
export const filmstripHeight = (winH: number, sprockets: boolean) =>
  filmstripThumb(winH) +
  (sprockets ? 2 * THUMB_STRIP.sprockets : THUMB_STRIP.plainEdge) +
  THUMB_STRIP.edgePrint +
  FILMSTRIP.pad;
