// The export dialog's words for the core's plan (§6.9, FR-LAB-12): what
// the backend decided, said. The rule (which frames each offer exports,
// what stops an export) is the core's; nothing is counted here.
import type {
  ExportBlock,
  ExportNote,
  ExportPlan,
  ExportSettings,
  FrameId,
  FrameState,
  Offer,
} from '../backend/contract.gen';
import { middleCut, problemText } from './template';

/** A frame's number, from its id ("f0016" → 16). */
export const frameNumber = (frame: FrameId) => Number(frame.replace(/\D/g, ''));

/** A frame's state in the plan, by its number. */
export function stateIn(plan: ExportPlan, n: number): FrameState {
  if (plan.accepted.includes(n)) return 'accepted';
  if (plan.corrected.includes(n)) return 'corrected';
  if (plan.skipped.includes(n)) return 'skipped';
  return 'auto';
}

/** An offer's button: "Export 14 accepted", "Export all 35", "Export frame 16", "Export 4 frames". */
export function offerLabel(offer: Offer, plan: ExportPlan): string {
  switch (offer.offer.type) {
    case 'accepted':
      return plan.offers.length > 1 ? `Export ${offer.count} accepted` : `Export ${offer.count}`;
    case 'all':
      return `Export all ${offer.count}`;
    case 'frame':
      return `Export frame ${frameNumber(offer.offer.frame)}`;
    // The selection's (FR-ROLL-03), and `halid convert`'s.
    case 'frames':
      return `Export ${offer.count} frames`;
  }
}

export const NOTES = {
  noneAccepted: 'No frames accepted yet.',
} as const satisfies Record<ExportNote, string>;

/** Why an export can't start (v7's ExportBlocked). */
export function blockText(block: ExportBlock, settings?: ExportSettings): string {
  switch (block.type) {
    case 'offline':
      return 'The roll is offline — locate the drive to export.';
    case 'notAnalysed':
      return 'This variant hasn’t been analysed yet — open it once to export.';
    case 'template':
      return `The file name has an error: ${problemText(block.error.problem)}`;
    case 'noFolder':
      return '“A folder…” is chosen, but no folder is set yet.';
    case 'notWritable':
      return settings?.destination === 'folder'
        ? `${middleCut(block.folder, 40)} can’t be written to — choose another folder.`
        : `The scan’s folder can’t be written to — ${middleCut(block.folder, 40)}. Choose a folder to export into instead.`;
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
    case 'offline':
    case 'notAnalysed':
      return null;
  }
}
