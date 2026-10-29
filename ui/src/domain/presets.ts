// Export presets (FR-EXP-08) as the UI words them: what a preset's
// settings are, in the words of the Export tab's controls.
import type { ExportSettings } from '../backend/contract.gen';
import { choiceLabel, CONTROLS } from './controls';

/** A preset's settings, by the Export tab's labels: [label, value] pairs. */
export function presetSummary(s: ExportSettings): [string, string][] {
  const format =
    s.format === 'jpeg'
      ? `${choiceLabel('exportFormat', s.format)} · quality ${s.quality}`
      : `${choiceLabel('exportFormat', s.format)} · ${choiceLabel('exportCompression', s.compression)}`;
  return [
    [CONTROLS.exportFormat.label, format],
    [CONTROLS.exportSpace.label, choiceLabel('exportSpace', s.space) ?? s.space],
    [CONTROLS.exportSize.label, s.size === 'longEdge' ? `Long edge ${s.longEdge} px` : 'Full'],
    [CONTROLS.exportMetadata.label, s.metadata ? 'On' : 'Off'],
    [CONTROLS.exportTemplate.label, s.template],
    [
      CONTROLS.exportDestination.label,
      s.destination === 'folder' ? (s.folder ?? 'A folder, not chosen yet') : 'Beside the RAW files',
    ],
    [CONTROLS.exportIfExists.label, choiceLabel('exportIfExists', s.ifExists) ?? s.ifExists],
  ];
}
