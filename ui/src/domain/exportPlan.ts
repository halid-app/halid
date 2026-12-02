// The export dialog's words for the core's plan (§6.9, FR-LAB-12); nothing is counted here.
import type {
  ExportBlock,
  ExportNote,
  ExportPlan,
  ExportSettings,
  FrameId,
  FrameState,
  IfExists,
  Offer,
} from '../backend/contract.gen';
import { middleCut, problemText } from './template';

/** A frame's number, from its id ("f0016" → 16). */
export const frameNumber = (frame: FrameId) => Number(frame.replace(/\D/g, ''));

export function stateIn(plan: ExportPlan, n: number): FrameState {
  if (plan.accepted.includes(n)) return 'accepted';
  if (plan.corrected.includes(n)) return 'corrected';
  if (plan.skipped.includes(n)) return 'skipped';
  return 'auto';
}

/** An offer's button: "Export 14 accepted", "Export 34 not skipped", "Export all 35", "Export frame 16", "Export 4 frames". */
export function offerLabel(offer: Offer, plan: ExportPlan): string {
  switch (offer.offer.type) {
    case 'accepted':
      return plan.offers.length > 1 ? `Export ${offer.count} accepted` : `Export ${offer.count}`;
    case 'notSkipped':
      return `Export ${offer.count} not skipped`;
    case 'all':
      return `Export all ${offer.count}`;
    case 'frame':
      return `Export frame ${frameNumber(offer.offer.frame)}`;
    // The selection's (FR-ROLL-03).
    case 'frames':
      return `Export ${offer.count} frames`;
  }
}

export const NOTES = {
  noneAccepted: 'No frames accepted yet.',
} as const satisfies Record<ExportNote, string>;

/** Why an export can't start (ExportBlocked). */
export function blockText(block: ExportBlock, settings?: ExportSettings): string {
  switch (block.type) {
    case 'offline':
      return 'The roll is offline — locate the drive to export.';
    case 'notAnalysed':
      return 'This variant hasn’t been analysed yet. Opening it analyses it; then export.';
    case 'template':
      return `The file name has an error: ${problemText(block.error.problem)}`;
    case 'noFolder':
      return '“A folder…” is chosen, but no folder is set yet.';
    case 'notWritable':
      return settings?.destination === 'folder'
        ? `${middleCut(block.folder, 40)} can’t be written to — choose another folder.`
        : `The scan’s folder can’t be written to — ${middleCut(block.folder, 40)}. Choose a folder to export into: later exports go there too, from any roll.`;
  }
}

/** What fixes it from the dialog, when something can: its button. */
export function blockButton(block: ExportBlock): string | null {
  switch (block.type) {
    case 'template':
      return 'Fix the file name';
    case 'noFolder':
      return 'Choose…';
    case 'notWritable':
      return 'Choose a folder…';
    case 'notAnalysed':
      return 'Open the variant';
    case 'offline':
      return null;
  }
}

/** What happens to the offer's files already in the folder, when it isn't plain: "4 of the 36 files are there already: they’ll be replaced." */
export function existingText(offer: Offer, ifExists: IfExists): string | null {
  const n = offer.existing;
  if (!n)
    return ifExists === 'keepBoth'
      ? null
      : `None of the files are there yet · one that is would be ${IF_EXISTS_DONE[ifExists]}`;
  const files =
    n === offer.count
      ? n === 1
        ? 'The file is'
        : `All ${n} files are`
      : `${n} of the ${offer.count} files ${n === 1 ? 'is' : 'are'}`;
  return `${files} there already: ${IF_EXISTS_WILL[ifExists][n === 1 ? 0 : 1]}`;
}

const IF_EXISTS_DONE = { replace: 'replaced', skip: 'kept, and its frame not written' } as const;

const IF_EXISTS_WILL = {
  replace: ['it’ll be replaced', 'they’ll be replaced'],
  skip: ['it stays, and its frame isn’t written', 'they stay, and their frames aren’t written'],
  keepBoth: ['the new one gets _2, and both stay', 'the new ones get _2, and both stay'],
} as const satisfies Record<IfExists, readonly [string, string]>;
