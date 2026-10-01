// What the UI says about a flat-field frame (FR-LENS-03). The backend checks
// it and says what is wrong; the words are the UI's.
import type { FlatWarning } from '../backend/contract.gen';

const share = (v: number) => `${(v * 100).toFixed(v < 0.1 ? 1 : 0)}%`;
const size = ([w, h]: [number, number]) => `${w}×${h}`;

const WORDS: { [T in FlatWarning['type']]: (w: Extract<FlatWarning, { type: T }>) => string } = {
  clipped: (w) => `${share(w.fraction)} of it is clipped: expose it so the brightest channel sits just below clipping.`,
  underexposed: (w) =>
    `It’s underexposed: its brightest channel peaks at ${share(w.brightest)} of full scale. Expose it to just below clipping.`,
  cameraMismatch: (w) => `It was shot with the ${w.flat}, the frames with the ${w.roll}.`,
  orientationMismatch: (w) => `It’s turned 90° from the frames: ${size(w.flat)} against ${size(w.roll)}.`,
  sizeMismatch: (w) => `It’s ${size(w.flat)}, and the frames are ${size(w.roll)}.`,
};

export const flatWarningText = (w: FlatWarning) => (WORDS[w.type] as (w: FlatWarning) => string)(w);
