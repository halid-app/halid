// The roll page's Conversion section (FR-LIB-13) as rows: the selected
// variant's own settings, to read: process, the B&W source with a line on
// what it does, where auto levels come from, and its recipe (FR-ADJ-06).
// They're changed in Edit's sidebar. An offline scan's are in its folder,
// out of reach.
import type { Control, VariantView } from '../backend/contract.gen';
import { CONTROLS, noteOf, valueText } from '../domain/controls';
import { applies, type Specs } from './model';
import { recipeShownRows, type RecipesInput } from './recipe';
import { group, note, type Row } from './rows';

const heading = (frames: number) => group(`CONVERSION · APPLIES TO ALL ${frames} FRAMES`, true);

export function conversionRows(specs: Specs, view: VariantView, frames: number, recipes: RecipesInput): Row[] {
  /** A setting as it is, when it applies (the B&W source on B&W), and the line on what its value does. */
  const shown = (control: Control): Row[] => {
    const spec = specs[control];
    if (!spec || !applies(spec, view.controls, specs)) return [];
    const value = view.controls[control] ?? spec.kind.default;
    const explained = noteOf(control, value);
    return [
      note(control, CONTROLS[control].label, valueText(control, spec.kind, value)),
      ...(explained ? [note(`${control}Note`, '', explained, 'tertiary', true)] : []),
    ];
  };
  return [
    heading(frames),
    ...shown('process'),
    ...shown('bwSource'),
    ...shown('levelsFrom'),
    ...recipeShownRows(view, recipes),
    note(
      'whereChanged',
      '',
      'Changed in Edit: process on the Base tab, auto levels on Levels, the recipe on Lab.',
      'tertiary',
      true,
    ),
  ];
}

/** An offline scan's variant (FR-LIB-11): its settings are kept in its folder. */
export function offlineConversionRows(frames: number): Row[] {
  return [
    heading(frames),
    note('conversionOffline', '', 'Kept in the scan’s folder — connect its drive to see them.', 'tertiary', true),
  ];
}
