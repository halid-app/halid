// The export dialog's words for the core's plan (§6.9, FR-LAB-12): what
// the backend decided, said. The rule (which frames each offer exports,
// what stops an export) is the core's; nothing is counted here.
import type { ExportBlock, ExportNote, ExportPlan, Offer } from '../backend/contract.gen';
import { choiceLabel } from './controls';

/** An offer's button: "Export 14 accepted", "Export all 35", "Export frame 16". */
export function offerLabel(offer: Offer, plan: ExportPlan): string {
  switch (offer.offer.type) {
    case 'accepted':
      return plan.offers.length > 1 ? `Export ${offer.count} accepted` : `Export ${offer.count}`;
    case 'all':
      return `Export all ${offer.count}`;
    case 'frame': {
      const frame = offer.offer.frame;
      return `Export frame ${Number(frame.replace(/\D/g, ''))}`;
    }
  }
}

export const NOTES = {
  noneAccepted: 'No frames accepted yet.',
  everySkipped: 'Every frame is skipped — nothing to export.',
} as const satisfies Record<ExportNote, string>;

/** Why an export can't start. */
export function blockText(block: ExportBlock): string {
  switch (block.type) {
    case 'offline':
      return 'The roll is offline — locate the drive to export.';
    case 'notAnalysed':
      return 'This variant hasn’t been analysed yet — open it once to export.';
    case 'template':
      return 'The file name template has an error — fix it in the export settings.';
    case 'noFolder':
      return 'No folder is chosen to export into.';
    case 'notWritable':
      return `${block.folder} can’t be written to — choose a folder to export into.`;
  }
}

/** The settings an export uses, in one line: "TIFF 16-bit · Adobe RGB · full size". */
export function settingsLine(plan: ExportPlan): string {
  const s = plan.settings;
  const format = s.format === 'jpeg' ? `JPEG ${s.quality}` : (choiceLabel('exportFormat', s.format) ?? s.format);
  const size = s.size === 'longEdge' ? `${s.longEdge} px` : 'full size';
  return [format, choiceLabel('exportSpace', s.space) ?? s.space, size, ...(plan.greyscale ? ['greyscale'] : [])].join(' · ');
}
