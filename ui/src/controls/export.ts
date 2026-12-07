// The export settings as rows (§6.9): Edit's Export tab, and the export dialog's Settings.
import type { Control, ExportPreset, NamePreview, Op, TokenSpec } from '../backend/contract.gen';
import { CONTROLS, tipOf } from '../domain/controls';
import { keyLabel } from '../keys/describe';
import type { DataState, Values } from '../store/data';
import { viewChoice, type Specs } from './model';
import { controlRow, group, note, settingRows, type Row, type RowButton } from './rows';

export interface ExportInput {
  specs: Specs;
  values: Values;
  tokens: TokenSpec[];
  preview: NamePreview | null;
  writable: DataState['writable'];
  presets: { list: readonly ExportPreset[]; chosen: string | null; changed: boolean };
}

export interface ExportActions {
  set(control: Control, op: Op): void;
  chooseFolder(): void;
  exportFrame(): void;
  exportRoll(): void;
  choosePreset(preset: string | null): void;
  savePreset(): void;
  savePresetAs(): void;
  openPresets(): void;
}

/** Choosing a preset sets every setting below; saving keeps them (FR-EXP-08). */
function presetRows({ list, chosen, changed }: ExportInput['presets'], act: ExportActions): Row[] {
  const saveAs: RowButton = { id: 'presetSaveAs', label: 'Save as new…', run: act.savePresetAs };
  if (!list.length)
    return [{ type: 'buttons', key: 'presetButtons', buttons: [{ ...saveAs, label: 'Save as a preset…' }] }];
  const options = [{ value: '', label: 'None' }, ...list.map((p) => ({ value: p.name, label: p.name }))];
  const words = { label: 'Preset', tip: 'Choosing a preset sets every export setting below to it.' };
  const preset = viewChoice('exportPreset', words, options, chosen ?? '', (to) => act.choosePreset(to || null));
  const save: RowButton[] =
    chosen && changed ? [{ id: 'presetSave', label: `Save “${chosen}”`, run: act.savePreset }] : [];
  return [
    controlRow(preset),
    ...(chosen && changed ? [note('presetChanged', '', 'Changed since it was chosen', 'accent')] : []),
    {
      type: 'buttons',
      key: 'presetButtons',
      buttons: [...save, saveAs, { id: 'presets', label: 'Presets…', run: act.openPresets }],
    },
  ];
}

export function exportRows(
  { specs, values, tokens, preview, writable, presets }: ExportInput,
  act: ExportActions,
  buttons = true,
): Row[] {
  const setting = settingRows(specs, () => values, act.set);
  const folder = values.exportDestination === 'folder';
  const path = preview?.destination;
  const template = String(values.exportTemplate ?? specs.exportTemplate?.kind.default ?? '');
  return [
    { type: 'line', key: 'yours', text: 'Your settings — every export, from any roll, uses them.' },
    group('PRESET'),
    ...presetRows(presets, act),
    group('FILE'),
    ...setting('exportFormat'),
    ...setting('exportCompression'),
    ...setting('exportQuality'),
    ...setting('exportSpace'),
    ...setting('exportSize'),
    ...setting('exportLongEdge'),
    ...setting('exportMetadata'),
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
            warning: writable[path] === false ? 'read-only drive' : undefined,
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
