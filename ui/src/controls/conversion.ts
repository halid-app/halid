// The roll page's Conversion section (FR-LIB-13) as rows: the selected
// variant's own settings, from the registry: process, the B&W source with
// a line on what it does, and where auto levels come from. An offline
// scan's are in its folder, out of reach.
import type { Control, ControlValue, Op, VariantView } from '../backend/contract.gen';
import { noteOf } from '../domain/controls';
import { applies, settingControl, type Specs } from './model';
import { controlRow, group, note, type Row } from './rows';

const heading = (frames: number) => group(`CONVERSION · APPLIES TO ALL ${frames} FRAMES`, true);

export function conversionRows(
  specs: Specs,
  view: VariantView,
  frames: number,
  change: (control: Control, op: Op) => void,
): Row[] {
  const setting = (control: Control): Row[] => {
    const spec = specs[control];
    // The heading says they change every frame: no ALL tag on each.
    return spec && applies(spec, view.controls, specs)
      ? [controlRow(settingControl(spec, view.controls[control], (op) => change(control, op), { all: false }))]
      : [];
  };
  const explained = (control: Control, value: ControlValue | undefined): Row[] => {
    const text = noteOf(control, value);
    return text ? [note(`${control}Note`, '', text, 'tertiary', true)] : [];
  };
  // The B&W source applies on B&W only (the registry says so), with a line on what it does.
  const bwSource = setting('bwSource');
  return [
    heading(frames),
    ...setting('process'),
    ...(bwSource.length ? [...bwSource, ...explained('bwSource', view.controls.bwSource)] : []),
    ...setting('levelsFrom'),
  ];
}

/** An offline scan's variant (FR-LIB-11): its settings are kept in its folder. */
export function offlineConversionRows(frames: number): Row[] {
  return [
    heading(frames),
    note(
      'conversionOffline',
      '',
      'Kept in the scan’s folder — connect its drive to see and change them.',
      'tertiary',
      true,
    ),
  ];
}
