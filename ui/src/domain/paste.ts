// Copy and paste between frames (FR-ROLL-01, -02): the groups a paste takes,
// as the paste dialog lists them with what was copied in each, and what the
// toasts say. What a group holds is the core's (`controls::paste`).
import type { Copied, FilmType, LevelsMode, PasteGroup } from '../backend/contract.gen';
import { readoutText } from './steps';

const triple = (xs: readonly number[]) => xs.map((v) => v.toFixed(2)).join('/');
const degrees = (v: number) => `${v < 0 ? '−' : '+'}${Math.abs(v).toFixed(1)}°`;

export const PASTE_GROUPS = [
  { group: 'lab', label: 'Lab steps', short: 'Lab', value: (c: Copied, film: FilmType) => readoutText(film, c.steps) },
  {
    group: 'levels',
    label: 'Levels',
    short: 'levels',
    value: (c: Copied, _film: FilmType, from: LevelsMode) =>
      `${c.edit.levels ? 'locked' : `follows ${from === 'frame' ? 'the frame' : 'the roll'}`} · black ${triple(c.edit.fineTune.black)} · white ${triple(c.edit.fineTune.white)}`,
  },
  {
    group: 'geometry',
    label: 'Straighten, rotate, flip',
    short: 'straighten, rotate, flip',
    // As the copied frame's controls read them: straighten and rotate as shown.
    value: (c: Copied) =>
      `${degrees(Number(c.controls.straighten ?? 0))} · ${c.controls.rotate ?? 0}° · flip ${c.edit.geometry.flip ? 'on' : 'off'}`,
  },
] as const satisfies readonly {
  group: PasteGroup;
  label: string;
  short: string;
  value: (c: Copied, film: FilmType, from: LevelsMode) => string;
}[];

/** Every group: what a plain paste takes at first. */
export const PASTE_ALL: PasteGroup[] = PASTE_GROUPS.map((g) => g.group);

export const copiedText = (index: number, paste: string, choose: string) =>
  `Copied frame ${index}'s settings · ${paste} pastes · ${choose} chooses what`;

/** "Pasted to frame 17: Lab, levels" in the dialog's order. */
/** A paste's toast: onto a frame, or the frames `first` to `last` of a selection (by number). */
export const pastedText = (first: number, groups: readonly PasteGroup[], last = first) =>
  `Pasted to ${last > first ? `frames ${first}–${last}` : `frame ${first}`}: ${PASTE_GROUPS.filter((g) =>
    groups.includes(g.group),
  )
    .map((g) => g.short)
    .join(', ')}`;
