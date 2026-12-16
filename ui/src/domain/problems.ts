// What went wrong, in words (NFR-REL-03); what the system said goes in the log (FR-HELP-04).
import type { AnalysisProblem, FileProblem, FrameProblem, SaveProblem } from '../backend/contract.gen';
import type { NotStarted } from '../backend/client';
import { baseName } from '../lib/paths';

export function fileProblemText(p: FileProblem): string {
  switch (p) {
    case 'notFound':
      return 'it isn’t there';
    case 'noPermission':
      return 'Halid isn’t allowed to open it';
    case 'diskFull':
      return 'the disk is full';
    case 'readOnly':
      return 'its disk or folder can’t be written to';
    case 'notRaw':
      return 'it isn’t a RAW file Halid reads, or it’s damaged';
    case 'other':
      return 'something went wrong — the log says what';
  }
}

/** Why Halid couldn't start, and what to do: nothing was changed. */
export function notStartedText(why: NotStarted): string {
  if (why.type === 'alreadyOpen')
    return 'Halid is open in another window, and two would write over each other’s changes. Nothing was changed: quit this one, and go on in the other.';
  const p = why.problem;
  const name = baseName(p.file);
  switch (p.type) {
    case 'newer':
      return `${name} was saved by a newer version of Halid, and this one can’t read it. Nothing was changed: install the latest version to go on.`;
    case 'damaged':
      return `${name} is damaged, and has no good copy to come back from. Nothing was changed. To start without it, move it out of its folder.`;
    case 'unreadable':
      return `Halid can’t read ${name}: ${fileProblemText(p.problem)}. Nothing was changed.`;
  }
}

export function saveProblemText(p: SaveProblem): string {
  switch (p.type) {
    case 'file':
      return fileProblemText(p.problem);
    case 'newer':
      return 'a newer version of Halid saved it, and this one won’t write over that — update the app';
    case 'folderGone':
      return 'its folder is gone';
  }
}

/** A frame's note: `CAN’T READ` or `NOT RENDERED`, and why. */
export function frameProblem(p: FrameProblem): { label: string; text: string } {
  return p.type === 'unreadable'
    ? { label: 'CAN’T READ', text: `Can’t read the RAW file: ${fileProblemText(p.problem)}` }
    : { label: 'NOT RENDERED', text: `Couldn’t render the frame: ${fileProblemText(p.problem)}` };
}

/** Why a variant's analysis found no base and levels. */
export function analysisProblem(p: AnalysisProblem): { label: string; text: string } {
  switch (p) {
    case 'noBase':
      return {
        label: 'NO FILM BASE',
        text: 'No frame showed the film base: sample the unexposed film edge with the base eyedropper',
      };
  }
}

/** Frames whose rebate clips in the RAW: the scan was made too bright (§4). */
export function baseClips(frames: number): { label: string; text: string } {
  return {
    label: 'BASE CLIPS',
    text: `The film base clips in the RAW of ${frames} ${frames > 1 ? 'frames' : 'frame'}: the roll was scanned too bright, so their crops and deepest shadows may be off. Scan it again a little darker, with the rebate just below clipping.`,
  };
}
