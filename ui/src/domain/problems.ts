// What went wrong, in words (NFR-REL-03): the backend says what kind of
// problem it was, as a type, and what the system said goes in its log
// (FR-HELP-04). The words are the UI's.
import type { AnalysisProblem, FileProblem, FrameProblem, SaveProblem } from '../backend/contract.gen';

/** What went wrong with a file. */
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

/** Why a document couldn't be saved. */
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
