// The export settings as rows (§6.9, v7's ExportSettings): Edit's Export
// tab, and the export dialog's Settings (#115). The settings are the
// user's, declared in the registry; which apply (a TIFF's compression, a
// JPEG's quality, the long edge, the folder) is the registry's `applies`.
import type { Control, NamePreview, Op, TokenSpec } from '../backend/contract.gen';
import { CONTROLS, tipOf } from '../domain/controls';
import { keyLabel } from '../keys/describe';
import type { Values } from '../store/data';
import { applies, settingControl, type Specs } from './model';
import { controlRow, group, note, type Row } from './rows';

export interface ExportInput {
  specs: Specs;
  values: Values;
  tokens: TokenSpec[];
  /** The frame on show's name and destination, when there is one. */
  preview: NamePreview | null;
}

export interface ExportActions {
  set(control: Control, op: Op): void;
  chooseFolder(): void;
  exportFrame(): void;
  exportRoll(): void;
}

export function exportRows({ specs, values, tokens, preview }: ExportInput, act: ExportActions, buttons = true): Row[] {
  const setting = (control: Control): Row[] => {
    const spec = specs[control];
    return spec && applies(spec, values, specs)
      ? [controlRow(settingControl(spec, values[control], (op) => act.set(control, op)))]
      : [];
  };
  const folder = values.exportDestination === 'folder';
  const path = preview?.destination;
  const template = String(values.exportTemplate ?? specs.exportTemplate?.kind.default ?? '');
  return [
    { type: 'line', key: 'yours', text: 'Your settings — every export, from any roll, uses them.' },
    group('FILE'),
    ...setting('exportFormat'),
    ...setting('exportCompression'),
    ...setting('exportQuality'),
    ...setting('exportSpace'),
    ...setting('exportSize'),
    ...setting('exportLongEdge'),
    group('NAME'),
    {
      type: 'template',
      key: 'exportTemplate',
      label: CONTROLS.exportTemplate.label,
      tip: tipOf('exportTemplate', template),
      value: template,
      preview,
      tokens,
    },
    group('DESTINATION'),
    ...setting('exportDestination'),
    ...(path
      ? [
          {
            type: 'path' as const,
            key: 'destination',
            label: '',
            path,
            warning: preview?.writable === false ? 'read-only drive' : undefined,
          },
        ]
      : folder
        ? [note('noFolder', '', 'No folder chosen yet.', 'fg')]
        : []),
    ...(folder
      ? [
          {
            type: 'buttons' as const,
            key: 'chooseFolder',
            buttons: [{ id: 'chooseFolder', label: 'Choose…', run: act.chooseFolder }],
          },
        ]
      : []),
    ...setting('exportIfExists'),
    ...(buttons
      ? [
          {
            type: 'buttons' as const,
            key: 'export',
            buttons: [
              { id: 'exportFrame', label: 'Export this frame…', keys: keyLabel('export.frame'), run: act.exportFrame },
              { id: 'exportRoll', label: 'Export roll…', keys: keyLabel('export.open'), run: act.exportRoll },
            ],
          },
        ]
      : []),
  ];
}
