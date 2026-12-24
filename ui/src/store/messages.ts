// The backend says why it refused a command (a `CommandError`); the words are the UI's.
import type { CommandError, StateProblem, Thing } from '../backend/contract.gen';
import { CONTROLS, SCOPES, SURFACES } from '../domain/controls';
import { blockText } from '../domain/exportPlan';
import { fileProblemText } from '../domain/problems';
import { clipboardLabel } from '../keys/clipboardKeys';
import { keyLabel } from '../keys/describe';
import { baseName } from '../lib/paths';

export type Messages = { [T in CommandError['type']]?: string | null };

/** A change to a frame, or to several from it, said with the key that takes it back (FR-LAB-11). */
export const undoable = (text: string) => `${text} · ${keyLabel('frame.undo', ['edit'])} undoes`;

/** Why a folder's saved settings can't be read (NFR-REL-02): nothing was changed there. */
export function stateProblemText(p: StateProblem): string {
  switch (p.type) {
    case 'newer':
      return 'These settings were saved by a newer version of the app — update it to open them. Nothing was changed';
    case 'damaged':
      return `${baseName(p.file)} is damaged, and has no good copy to come back from. Nothing was changed`;
    case 'unreadable':
      return `Can’t read ${baseName(p.file)}: ${fileProblemText(p.problem)}. Nothing was changed`;
  }
}

export const OFFLINE = {
  edit: 'Roll is offline — locate the drive to edit',
  review: 'Roll is offline — locate the drive to review',
  export: 'Roll is offline — locate the drive to export',
} as const;

const GONE: Record<Thing, string> = {
  roll: 'That roll is no longer in the library',
  scan: 'That scan is no longer in the library',
  variant: 'That variant is no longer in the library',
  frame: 'That frame is no longer in the library',
  setup: 'That scan setup is no longer in the library',
  recipe: 'That recipe is no longer in the library',
  exportPreset: 'That export preset is no longer in the library',
  job: 'That export is no longer in the queue',
  earlierSettings: 'Those earlier settings are no longer beside the scan',
};

/** Accepted means seen (§5.3): the frames, by number, whose conversion hasn't come. */
function convertingText(frames: number[]): string {
  const [first, last] = [frames[0], frames[frames.length - 1]];
  if (frames.length === 1) return `Frame ${first} is still converting — accept it once done`;
  const which = last - first + 1 === frames.length ? `Frames ${first}–${last}` : `${frames.length} frames`;
  return `${which} are still converting — accept them once done`;
}

const DEFAULTS: { [T in CommandError['type']]: (e: Extract<CommandError, { type: T }>) => string } = {
  notFound: (e) => GONE[e.what],
  offline: () => OFFLINE.edit,
  noOpenScan: () => 'No scan is open',
  inactive: () => 'A B&W roll has no colour',
  lastVariant: () => 'A scan needs at least one variant',
  emptyName: () => 'A name can’t be empty',
  nameTaken: (e) => `“${e.name}” is taken — choose another name`,
  emptyFolder: () => 'No RAW files in this folder',
  unreadable: (e) => `Can’t read ${baseName(e.file)}: ${fileProblemText(e.problem)}`,
  notWritten: (e) => `Couldn’t write ${baseName(e.file)}: ${fileProblemText(e.problem)}`,
  emptyRegion: () => 'That region has nothing to sample — draw it over the picture',
  alreadyInLibrary: () => 'This scan is already in the library',
  settingsFound: () =>
    `This folder has Halid settings now — choose it again (${keyLabel('import.chooseFolder')}) to say what to do with them`,
  notLoaded: () => OFFLINE.edit,
  badValue: (e) => `${CONTROLS[e.control].label} doesn’t take that value`,
  wrongScope: (e) => `${CONTROLS[e.control].label} is set ${SCOPES[e.scope]}`,
  inactiveControl: (e) => `${CONTROLS[e.control].label} only applies to B&W rolls`,
  notRendered: () => 'Wait for the frame to render, then lock its levels',
  converting: (e) => convertingText(e.frames),
  notOnRebate: (e) => `That’s the ${SURFACES[e.on].toLowerCase()}: sample the unexposed film edge`,
  nothingCopied: () => `Nothing copied yet — ${clipboardLabel('copy')} copies the active frame’s settings`,
  noCapture: () => 'Wait for the frame to render',
  notAnalysed: () => 'The roll is still being analysed — try again in a moment',
  notThisScan: () => 'That folder holds a different scan',
  unreadableState: (e) => stateProblemText(e.problem),
  notDamaged: () => 'This scan’s settings aren’t damaged — there’s nothing to start over',
  nothingFound: () => 'Nothing found to add',
  noSavedState: () =>
    'That folder has the scan’s RAW files but not its saved settings — copy its .halid folder there too, or import it as a new scan',
  exportBlocked: (e) => blockText(e.block),
  nothingToExport: () => 'Nothing to export',
};

/** The message for `error`: from `overrides` when it has one (`null` says nothing), else the default. */
export function errorText(error: CommandError, overrides: Messages = {}): string | null {
  const override = overrides[error.type];
  if (override !== undefined) return override;
  return (DEFAULTS[error.type] as (e: CommandError) => string)(error);
}
